use crate::system::celestial_body::generator::{
    generate_acceptable_telluric_parameters, get_world_type,
};
use crate::system::celestial_body::moon::types::{MoonDistance, ParentBodyInfo};
use crate::system::celestial_body::moon::MoonGenerator;
use crate::system::celestial_body::telluric::peculiarities::generate_peculiarities;
use crate::system::celestial_body::telluric::types::TelluricBodyComposition;
use crate::system::celestial_body::telluric::TelluricBodyDetails;
use crate::system::celestial_body::traits::types::TelluricCoreDifference;
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::types::CelestialBodyComposition;
use crate::system::celestial_body::types::CelestialBodyDetails;
use crate::system::celestial_body::types::CelestialBodySize;
use crate::system::celestial_body::world::types::CelestialBodyCoreHeat;
use crate::system::celestial_body::world::types::CelestialBodyWorldType;
use crate::system::celestial_body::world::types::MagneticFieldStrength;
use crate::system::celestial_body::world::types::WorldClimateType;
use crate::system::celestial_body::world::types::WorldTemperatureCategory;
use crate::system::celestial_body::world::WorldGenerator;
use crate::system::celestial_body::CelestialBody;
use crate::system::celestial_disk::belt::types::CelestialBeltType;
use crate::system::celestial_disk::belt::CelestialBeltDetails;
use crate::system::celestial_disk::types::CelestialDiskType;
use crate::system::celestial_disk::CelestialDisk;
use crate::system::contents::utils::{calculate_blackbody_temperature, calculate_surface_gravity};
use crate::system::contents::zones::get_orbit_with_updated_zone;
use crate::system::orbital_point::generator::{
    complete_orbit_with_orbital_period, complete_orbit_with_rotation_and_axis,
};
use crate::system::orbital_point::types::AstronomicalObject;
use crate::system::orbital_point::types::Orbit;
use crate::system::orbital_point::OrbitalPoint;
use crate::system::star::types::StarGenContext;
use crate::utils::conversion::ConversionUtils;
use crate::utils::string::StringUtils;
use seeded_dice_roller::SeededDiceRoller;
use std::fmt::Write as _;

/// Telluric bodies are either rocky or metallic. The kind decides which sizes, densities and belts are possible.
struct TelluricKind {
    composition: TelluricBodyComposition,
    body_type: CelestialBodyComposition,
    /// The range of densities for a moon of this kind. Its size depends on its planet instead.
    moon: RolledWorld,
    /// Picks what has formed on an orbit. The lowest rolls give belts, and the higher the roll, the bigger the planet.
    from_roll: fn(i64) -> RolledBody,
}

const ROCKY: TelluricKind = TelluricKind {
    composition: TelluricBodyComposition::Rocky,
    body_type: CelestialBodyComposition::Rocky,
    moon: RolledWorld::new(CelestialBodySize::Puny, 3.0, 5.5),
    from_roll: rocky_body_from_roll,
};

const METALLIC: TelluricKind = TelluricKind {
    composition: TelluricBodyComposition::Metallic,
    body_type: CelestialBodyComposition::Metallic,
    moon: RolledWorld::new(CelestialBodySize::Puny, 5.0, 9.0),
    from_roll: metallic_body_from_roll,
};

/// What has formed on an orbit: a planet, or a belt if the matter there never gathered into one.
enum RolledBody {
    Belt(CelestialBeltType),
    World(RolledWorld),
}

#[derive(Clone, Copy)]
struct RolledWorld {
    size: CelestialBodySize,
    min_density: f64,
    max_density: f64,
    is_coreless: bool,
}

impl RolledWorld {
    const fn new(size: CelestialBodySize, min_density: f64, max_density: f64) -> Self {
        Self {
            size,
            min_density,
            max_density,
            is_coreless: false,
        }
    }

    const fn coreless(self) -> Self {
        Self {
            is_coreless: true,
            ..self
        }
    }
}

fn rocky_body_from_roll(roll: i64) -> RolledBody {
    use CelestialBeltType::{Ash, Asteroid, Debris};
    use CelestialBodySize::{Large, Small, Standard, Tiny};
    use RolledBody::{Belt, World};

    match roll {
        ..=21 => Belt(Debris),
        22..=86 => Belt(Asteroid),
        87..=96 => Belt(Ash),
        // Rock dwarf
        97..=161 => World(RolledWorld::new(Tiny, 3.3, 5.5)),
        // Coreless rock dwarf
        162..=163 => World(RolledWorld::new(Tiny, 3.0, 4.5).coreless()),
        // Rock dwarf
        164..=235 => World(RolledWorld::new(Small, 3.3, 5.5)),
        // Coreless rock dwarf
        236..=237 => World(RolledWorld::new(Small, 3.0, 4.5).coreless()),
        // Coreless rock planet
        238..=240 => World(RolledWorld::new(Standard, 3.0, 4.5).coreless()),
        // Rock planet
        241..=318 => World(RolledWorld::new(Standard, 4.4, 6.2)),
        // Rock giant
        319.. => World(RolledWorld::new(Large, 4.9, 7.0)),
    }
}

fn metallic_body_from_roll(roll: i64) -> RolledBody {
    use CelestialBeltType::{Dust, Meteoroid, Ore};
    use CelestialBodySize::{Large, Small, Standard, Tiny};
    use RolledBody::{Belt, World};

    match roll {
        ..=61 => Belt(Dust),
        62..=131 => Belt(Meteoroid),
        132..=141 => Belt(Ore),
        // Metal dwarf
        142..=221 => World(RolledWorld::new(Tiny, 5.0, 7.0)),
        // Solid metal dwarf
        222..=301 => World(RolledWorld::new(Tiny, 7.0, 15.0)),
        // Metal dwarf
        302..=311 => World(RolledWorld::new(Small, 6.0, 8.0)),
        // Solid metal dwarf
        312..=321 => World(RolledWorld::new(Small, 7.0, 15.0)),
        // Metal planet
        322..=391 => World(RolledWorld::new(Standard, 6.0, 8.0)),
        // Solid metal planet
        392..=393 => World(RolledWorld::new(Standard, 7.0, 15.0)),
        // Metal giant
        394.. => World(RolledWorld::new(Large, 6.0, 9.0)),
    }
}

impl TelluricBodyDetails {
    /// Generates a barebone rocky body to use in system generation.
    pub(crate) fn generate_rocky_body_stub(orbital_point_id: u32) -> CelestialBody {
        generate_body_stub(TelluricBodyComposition::Rocky, orbital_point_id)
    }

    /// Generates a barebone metallic body to use in system generation.
    pub(crate) fn generate_metallic_body_stub(orbital_point_id: u32) -> CelestialBody {
        generate_body_stub(TelluricBodyComposition::Metallic, orbital_point_id)
    }

    /// Generates a fully fledged telluric body.
    pub fn generate_rocky_body(
        ctx: &StarGenContext,
        body_id: u32,
        populated_orbit_index: u32,
        own_orbit: Option<Orbit>,
        orbit_distance: f64,
        orbits: Vec<Orbit>,
        next_id: &mut u32,
        size_modifier: i32,
        is_moon: bool,
        fixed_size: Option<CelestialBodySize>,
    ) -> (OrbitalPoint, Vec<OrbitalPoint>) {
        generate_body(
            ROCKY,
            ctx,
            body_id,
            populated_orbit_index,
            own_orbit,
            orbit_distance,
            orbits,
            next_id,
            size_modifier,
            is_moon,
            fixed_size,
        )
    }

    /// Generates a fully fledged metallic body.
    pub fn generate_metallic_body(
        ctx: &StarGenContext,
        body_id: u32,
        populated_orbit_index: u32,
        own_orbit: Option<Orbit>,
        orbit_distance: f64,
        orbits: Vec<Orbit>,
        next_id: &mut u32,
        size_modifier: i32,
        is_moon: bool,
        fixed_size: Option<CelestialBodySize>,
    ) -> (OrbitalPoint, Vec<OrbitalPoint>) {
        generate_body(
            METALLIC,
            ctx,
            body_id,
            populated_orbit_index,
            own_orbit,
            orbit_distance,
            orbits,
            next_id,
            size_modifier,
            is_moon,
            fixed_size,
        )
    }
}

fn generate_body_stub(
    composition: TelluricBodyComposition,
    orbital_point_id: u32,
) -> CelestialBody {
    CelestialBody {
        stub: true,
        name: "Temporary name".into(),
        orbit: None, // No need to fill it inside the object, a call to update_existing_orbits will be made at the end of the generation
        orbital_point_id,
        mass: 0.0,
        radius: 0.0,
        density: 0.0,
        gravity: 0.0,
        blackbody_temperature: 0,
        tidal_heating: 0,
        size: CelestialBodySize::Puny,
        details: CelestialBodyDetails::Telluric(TelluricBodyDetails::new(
            composition,
            CelestialBodyWorldType::Rock,
            Vec::new(),
            CelestialBodyCoreHeat::FrozenCore,
            MagneticFieldStrength::None,
            0.0,
            Vec::new(),
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            WorldTemperatureCategory::Frozen,
            WorldClimateType::Dead,
        )),
    }
}

/// Generates a planet with its moons, a single moon, or a belt if no planet has formed on this orbit.
fn generate_body(
    kind: TelluricKind,
    ctx: &StarGenContext,
    body_id: u32,
    populated_orbit_index: u32,
    own_orbit: Option<Orbit>,
    orbit_distance: f64,
    orbits: Vec<Orbit>,
    next_id: &mut u32,
    size_modifier: i32,
    is_moon: bool,
    fixed_size: Option<CelestialBodySize>,
) -> (OrbitalPoint, Vec<OrbitalPoint>) {
    let mut rng = ctx.system.with_step(&ctx.system.settings.seed, |step| {
        let _ = write!(
            step,
            "sys_{}_{}_str_{}_bdy{}",
            ctx.system.coord, ctx.system.system_index, ctx.star_id, body_id
        );
    });
    // Decides what has formed on the orbit of a planet. Moons don't need it, but it has to be rolled for them too:
    // the rolls after it depend on it.
    let roll = rng.roll(1, 400, size_modifier);
    let rolled_body = if is_moon {
        RolledBody::World(kind.moon)
    } else {
        (kind.from_roll)(roll)
    };
    let rolled_world = match rolled_body {
        RolledBody::World(world) => world,
        RolledBody::Belt(belt_type) => {
            let belt = make_belt(
                belt_type,
                &ctx.star_name,
                populated_orbit_index,
                body_id,
                own_orbit,
                orbits,
            );
            return (belt, Vec::new());
        }
    };
    let blackbody_temp = calculate_blackbody_temperature(ctx.star_luminosity, orbit_distance);
    let Characteristics {
        size,
        density,
        radius,
        mass,
        world_type,
        mut special_traits,
    } = generate_characteristics(
        kind.body_type,
        ctx,
        body_id,
        rolled_world,
        fixed_size,
        blackbody_temp,
        &mut rng,
    );

    // A moon turns around its planet, not around the star: its period and rotation come from the moon generator.
    let given_orbit = own_orbit.clone().unwrap_or_default();
    let mut orbit = if is_moon {
        given_orbit.clone()
    } else {
        complete_orbit_with_orbital_period(
            ctx.system.coord,
            ctx.system.system_index,
            ctx.star_id,
            ConversionUtils::solar_mass_to_earth_mass(ctx.star_mass),
            ctx.gas_giant_arrangement,
            body_id,
            &own_orbit,
            orbit_distance,
            given_orbit.average_distance_from_system_center,
            false,
            blackbody_temp,
            mass,
            size,
            is_moon,
            ctx.settings(),
        )
    };
    orbit = get_orbit_with_updated_zone(orbit, blackbody_temp);

    let moons = MoonGenerator::generate_planets_moons(
        ctx,
        &ParentBodyInfo {
            parent_orbit: given_orbit,
            planet_id: body_id,
            planet_size: size,
            planet_mass: mass,
            planet_density: density,
            planet_radius: radius,
            planet_orbital_period: orbit.orbital_period,
            blackbody_temperature: blackbody_temp,
        },
        populated_orbit_index,
        is_moon,
        next_id,
    );

    if !is_moon {
        orbit = complete_orbit_with_rotation_and_axis(
            ctx.system.coord,
            ctx.system.system_index,
            ctx.star_id,
            ctx.star_age,
            ConversionUtils::solar_mass_to_earth_mass(ctx.star_mass),
            None,
            ctx.gas_giant_arrangement,
            ctx.system.system_traits,
            body_id,
            &Some(orbit),
            orbit_distance,
            false,
            blackbody_temp,
            mass,
            radius,
            size,
            &mut special_traits,
            &moons,
            is_moon,
            MoonDistance::Any,
            ctx.settings(),
        );
    }

    let world = WorldGenerator::bundle_world_first_pass(
        ctx.star_name.clone(),
        populated_orbit_index,
        body_id,
        orbit,
        orbits,
        size,
        blackbody_temp,
        density,
        radius,
        mass,
        calculate_surface_gravity(density, radius),
        kind.composition,
        world_type,
        special_traits,
        &moons,
        is_moon,
    );
    (world, moons)
}

/// The physical characteristics of a body.
struct Characteristics {
    size: CelestialBodySize,
    density: f32,
    radius: f64,
    mass: f64,
    world_type: CelestialBodyWorldType,
    special_traits: Vec<CelestialBodySpecialTrait>,
}

fn generate_characteristics(
    body_type: CelestialBodyComposition,
    ctx: &StarGenContext,
    body_id: u32,
    rolled_world: RolledWorld,
    fixed_size: Option<CelestialBodySize>,
    blackbody_temp: u32,
    rng: &mut SeededDiceRoller,
) -> Characteristics {
    let RolledWorld {
        size,
        mut min_density,
        mut max_density,
        is_coreless,
    } = rolled_world;
    let size = fixed_size.unwrap_or(size);
    let mut special_traits = Vec::new();
    if is_coreless {
        special_traits.push(CelestialBodySpecialTrait::UnusualCore(
            TelluricCoreDifference::Coreless,
        ));
    }
    generate_peculiarities(
        ctx,
        body_id,
        size,
        &mut min_density,
        &mut max_density,
        &mut special_traits,
    );
    let (density, size, radius, mass) = generate_acceptable_telluric_parameters(
        rng,
        min_density,
        max_density,
        size,
        blackbody_temp,
    );
    let world_type = get_world_type(
        size,
        body_type,
        blackbody_temp,
        ctx.primary_star_mass,
        ctx.star_age,
        rng,
    );
    Characteristics {
        size,
        density,
        radius,
        mass,
        world_type,
        special_traits,
    }
}

/// Creates a belt of rock, metal or dust around a star.
pub(crate) fn make_belt(
    belt_type: CelestialBeltType,
    star_name: &str,
    populated_orbit_index: u32,
    orbital_point_id: u32,
    own_orbit: Option<Orbit>,
    orbits: Vec<Orbit>,
) -> OrbitalPoint {
    OrbitalPoint::new(
        orbital_point_id,
        own_orbit.clone(),
        AstronomicalObject::TelluricDisk(CelestialDisk::new(
            own_orbit,
            orbital_point_id,
            format!(
                "{}{}",
                star_name,
                StringUtils::number_to_lowercase_letter(populated_orbit_index as u8 + 1)
            )
            .into(),
            CelestialDiskType::Belt(CelestialBeltDetails::new(belt_type)),
        )),
        orbits,
    )
}
