use crate::system::celestial_body::generator::{
    generate_acceptable_telluric_parameters, get_world_type,
};
use crate::system::celestial_body::moon::types::ParentBodyInfo;
use crate::system::celestial_body::moon::MoonGenerator;
use crate::system::celestial_body::place::BodyPlace;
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
use crate::system::contents::utils::calculate_surface_gravity;
use crate::system::contents::zones::get_orbit_with_updated_zone;
use crate::system::orbital_point::generator::{
    generate_path, generate_turning, OrbitingBody, Primary,
};
use crate::system::orbital_point::types::Orbit;
use crate::system::orbital_point::OrbitalPoint;
use crate::system::star::types::StarGenContext;
use seeded_dice_roller::SeededDiceRoller;

/// What a planet or moon with a solid surface is made of: mostly rock, metal or ice.
pub(crate) struct TelluricKind {
    pub composition: TelluricBodyComposition,
    pub body_type: CelestialBodyComposition,
    /// The range of densities for a moon of this kind. Its size depends on its planet instead.
    pub moon: RolledWorld,
}

const ROCKY: TelluricKind = TelluricKind {
    composition: TelluricBodyComposition::Rocky,
    body_type: CelestialBodyComposition::Rocky,
    moon: RolledWorld::new(CelestialBodySize::Puny, 3.0, 5.5),
};

const METALLIC: TelluricKind = TelluricKind {
    composition: TelluricBodyComposition::Metallic,
    body_type: CelestialBodyComposition::Metallic,
    moon: RolledWorld::new(CelestialBodySize::Puny, 5.0, 9.0),
};

/// What has formed on an orbit: a planet, or a belt if the matter there never gathered into one.
enum RolledBody {
    Belt(CelestialBeltType),
    World(RolledWorld),
}

#[derive(Clone, Copy)]
pub(crate) struct RolledWorld {
    size: CelestialBodySize,
    min_density: f64,
    max_density: f64,
    is_coreless: bool,
}

impl RolledWorld {
    pub const fn new(size: CelestialBodySize, min_density: f64, max_density: f64) -> Self {
        Self {
            size,
            min_density,
            max_density,
            is_coreless: false,
        }
    }

    pub const fn coreless(self) -> Self {
        Self {
            is_coreless: true,
            ..self
        }
    }
}

/// Picks what has formed on a rocky orbit. The lowest rolls give belts, and the higher the roll, the bigger the planet.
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

/// Picks what has formed on a metallic orbit, in the same order as for rocky ones.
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
            &ROCKY,
            rocky_body_from_roll,
            BodyPlace::new(
                ctx,
                body_id,
                populated_orbit_index,
                own_orbit,
                orbit_distance,
                orbits,
            ),
            size_modifier,
            is_moon,
            fixed_size,
            next_id,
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
            &METALLIC,
            metallic_body_from_roll,
            BodyPlace::new(
                ctx,
                body_id,
                populated_orbit_index,
                own_orbit,
                orbit_distance,
                orbits,
            ),
            size_modifier,
            is_moon,
            fixed_size,
            next_id,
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
    kind: &TelluricKind,
    from_roll: fn(i64) -> RolledBody,
    place: BodyPlace,
    size_modifier: i32,
    is_moon: bool,
    fixed_size: Option<CelestialBodySize>,
    next_id: &mut u32,
) -> (OrbitalPoint, Vec<OrbitalPoint>) {
    let mut rng = place.dice();
    // Decides what has formed on the orbit of a planet. Moons don't need it, but it has to be rolled for them too:
    // the rolls after it depend on it.
    let roll = rng.roll(1, 400, size_modifier);
    let rolled_body = if is_moon {
        RolledBody::World(kind.moon)
    } else {
        from_roll(roll)
    };
    match rolled_body {
        RolledBody::Belt(belt_type) => (place.into_belt(belt_type), Vec::new()),
        RolledBody::World(world) => {
            generate_world_and_moons(kind, place, world, is_moon, fixed_size, &mut rng, next_id)
        }
    }
}

/// Generates a planet with its moons, or a single moon, once the roll has decided how big and dense it may be.
pub(crate) fn generate_world_and_moons(
    kind: &TelluricKind,
    place: BodyPlace,
    rolled_world: RolledWorld,
    is_moon: bool,
    fixed_size: Option<CelestialBodySize>,
    rng: &mut SeededDiceRoller,
    next_id: &mut u32,
) -> (OrbitalPoint, Vec<OrbitalPoint>) {
    let BodyPlace {
        ctx,
        id,
        populated_orbit_index,
        own_orbit,
        distance,
        blackbody_temperature,
        orbits,
    } = place;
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
        id,
        rolled_world,
        fixed_size,
        blackbody_temperature,
        rng,
    );

    let body = OrbitingBody {
        ctx,
        id,
        distance,
        mass,
        radius,
        size,
        is_gas_giant: false,
        blackbody_temperature,
        around: Primary::Star,
    };
    let given_orbit = own_orbit.unwrap_or_default();
    let mut orbit = given_orbit.clone();
    // A moon turns around its planet, not around the star: its period and rotation come from the moon generator.
    if !is_moon {
        orbit = generate_path(&body, orbit);
    }
    // Icy bodies keep the zone of their star until their air is made.
    if kind.composition != TelluricBodyComposition::Icy {
        orbit = get_orbit_with_updated_zone(orbit, blackbody_temperature);
    }

    let moons = MoonGenerator::generate_planets_moons(
        ctx,
        &ParentBodyInfo {
            parent_orbit: given_orbit,
            planet_id: id,
            planet_size: size,
            planet_mass: mass,
            planet_density: density,
            planet_radius: radius,
            planet_orbital_period: orbit.orbital_period,
            blackbody_temperature,
        },
        populated_orbit_index,
        is_moon,
        next_id,
    );

    if !is_moon {
        orbit = generate_turning(&body, orbit, &moons, &mut special_traits);
    }

    let world = WorldGenerator::bundle_world_first_pass(
        ctx.star_name.clone(),
        populated_orbit_index,
        id,
        orbit,
        orbits,
        size,
        blackbody_temperature,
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
