use crate::system::celestial_body::icy::IcyBodyDetails;
use crate::system::celestial_body::moon::types::ParentBodyInfo;
use crate::system::celestial_body::moon::MoonGenerator;
use crate::system::celestial_body::place::BodyPlace;
use crate::system::celestial_body::telluric::generator::{
    generate_world_and_moons, RolledWorld, TelluricKind,
};
use crate::system::celestial_body::telluric::types::TelluricBodyComposition;
use crate::system::celestial_body::types::CelestialBodyComposition;
use crate::system::celestial_body::types::CelestialBodyDetails;
use crate::system::celestial_body::types::CelestialBodySize;
use crate::system::celestial_body::world::types::CelestialBodyWorldType;
use crate::system::celestial_body::CelestialBody;
use crate::system::celestial_disk::belt::types::CelestialBeltType;
use crate::system::contents::utils::{calculate_radius, calculate_surface_gravity};
use crate::system::contents::zones::get_orbit_with_updated_zone;
use crate::system::orbital_point::generator::{
    generate_path, generate_turning, OrbitingBody, Primary,
};
use crate::system::orbital_point::types::AstronomicalObject;
use crate::system::orbital_point::types::Orbit;
use crate::system::orbital_point::OrbitalPoint;
use crate::system::star::types::StarGenContext;
use seeded_dice_roller::SeededDiceRoller;

const ICY: TelluricKind = TelluricKind {
    composition: TelluricBodyComposition::Icy,
    body_type: CelestialBodyComposition::Icy,
    moon: RolledWorld::new(CelestialBodySize::Puny, 0.6, 3.0),
};

/// What has formed on an icy orbit.
enum RolledIcyBody {
    Belt(CelestialBeltType),
    /// Comets that surround the star on all sides, like the Oort cloud.
    CometCloud,
    World(RolledWorld),
    Giant(RolledGiant),
}

struct RolledGiant {
    size: CelestialBodySize,
    min_density: f64,
    max_density: f64,
}

/// Picks what has formed on an icy orbit. The lowest rolls give belts, and the higher the roll, the bigger the planet.
fn icy_body_from_roll(roll: i64, blackbody_temperature: u32) -> RolledIcyBody {
    use CelestialBeltType::{Asteroid, Comet, Debris, Dust, Frost};
    use CelestialBodySize::{Giant, Large, Small, Standard, Supergiant, Tiny};
    use RolledIcyBody::{Belt, CometCloud, World};

    // Where it is warmer, a belt of ice dries out and leaves its dust and rocks.
    let keeps_ice = blackbody_temperature < 170;
    // Big planets need water to grow, which the heat would drive away.
    let keeps_water = blackbody_temperature < 321;
    match roll {
        ..=21 if keeps_ice => Belt(Frost),
        ..=21 => Belt(Dust),
        22..=61 if keeps_ice => Belt(Comet),
        22..=61 => Belt(Debris),
        62..=65 if keeps_ice => CometCloud,
        62..=65 => Belt(Asteroid),
        // Coreless ice dwarf
        66..=105 => World(RolledWorld::new(Tiny, 1.0, 1.83).coreless()),
        // Ice dwarf
        106..=135 => World(RolledWorld::new(Tiny, 1.63, 2.6)),
        // Coreless ice dwarf
        136..=140 => World(RolledWorld::new(Small, 1.0, 1.5).coreless()),
        // Ice dwarf
        141..=170 => World(RolledWorld::new(Small, 1.5, 3.9)),
        // Coreless ice planet
        171..=175 => World(RolledWorld::new(Standard, 1.0, 1.5).coreless()),
        // Ice planet
        176..=255 => World(RolledWorld::new(Standard, 1.5, 5.5)),
        256.. if !keeps_water => World(RolledWorld::new(Standard, 1.5, 5.5)),
        // Ice small giant
        256..=305 => World(RolledWorld::new(Large, 1.2, 1.6)),
        // Ice giant
        306..=395 => RolledIcyBody::Giant(RolledGiant {
            size: Giant,
            min_density: 0.6,
            max_density: 1.3,
        }),
        // Ice supergiant
        396.. => RolledIcyBody::Giant(RolledGiant {
            size: Supergiant,
            min_density: 0.9,
            max_density: 1.6,
        }),
    }
}

impl IcyBodyDetails {
    pub(crate) fn generate_icy_body_stub(orbital_point_id: u32) -> CelestialBody {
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
            details: CelestialBodyDetails::Icy(IcyBodyDetails {
                world_type: CelestialBodyWorldType::Ice,
                special_traits: Vec::new(),
            }),
        }
    }

    /// Generates a fully fledged icy body.
    pub fn generate_icy_body(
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
        let place = BodyPlace::new(
            ctx,
            body_id,
            populated_orbit_index,
            own_orbit,
            orbit_distance,
            orbits,
        );
        let mut rng = place.dice();
        // Rolled for moons too: the rolls after it depend on it.
        let roll = rng.roll(1, 400, size_modifier);
        let rolled_body = if is_moon {
            RolledIcyBody::World(ICY.moon)
        } else {
            icy_body_from_roll(roll, place.blackbody_temperature)
        };
        match rolled_body {
            RolledIcyBody::Belt(belt_type) => (place.into_belt(belt_type), Vec::new()),
            RolledIcyBody::CometCloud => (place.into_comet_cloud(), Vec::new()),
            RolledIcyBody::World(world) => {
                generate_world_and_moons(&ICY, place, world, is_moon, fixed_size, &mut rng, next_id)
            }
            RolledIcyBody::Giant(giant) => generate_ice_giant(place, &giant, &mut rng, next_id),
        }
    }
}

/// Generates an ice giant and its moons.
fn generate_ice_giant(
    place: BodyPlace,
    giant: &RolledGiant,
    rng: &mut SeededDiceRoller,
    next_id: &mut u32,
) -> (OrbitalPoint, Vec<OrbitalPoint>) {
    let &RolledGiant {
        size,
        min_density,
        max_density,
    } = giant;
    let mass = roll_mass(size, rng);
    let density = rng.roll(
        1,
        ((max_density * 1000.0) as u32 - (min_density * 1000.0) as u32) + 1,
        (min_density * 1000.0) as i32 - 1,
    ) as f32
        / 1000.0;
    let radius = calculate_radius(mass, density as f64);
    let name = place.name();
    let BodyPlace {
        ctx,
        id,
        populated_orbit_index,
        own_orbit,
        distance,
        blackbody_temperature,
        orbits,
    } = place;

    let body = OrbitingBody {
        ctx,
        id,
        distance,
        mass,
        radius,
        size,
        is_gas_giant: true,
        blackbody_temperature,
        around: Primary::Star,
    };
    let mut orbit = generate_path(&body, own_orbit.unwrap_or_default());
    orbit = get_orbit_with_updated_zone(orbit, blackbody_temperature);

    let moons = MoonGenerator::generate_giants_moons(
        ctx,
        &ParentBodyInfo {
            parent_orbit: orbit.clone(),
            planet_id: id,
            planet_size: size,
            planet_mass: mass,
            planet_density: density,
            planet_radius: radius,
            planet_orbital_period: orbit.orbital_period,
            blackbody_temperature,
        },
        populated_orbit_index,
        false,
        next_id,
    );

    let mut special_traits = Vec::new();
    orbit = generate_turning(&body, orbit, &moons, &mut special_traits);

    let planet = CelestialBody::new(
        None, // No need to fill it inside the object, a call to update_existing_orbits will be made at the end of the generation
        id,
        name,
        mass,
        radius,
        density,
        calculate_surface_gravity(density, radius),
        blackbody_temperature,
        0,
        size,
        CelestialBodyDetails::Icy(IcyBodyDetails::new(
            CelestialBodyWorldType::VolatilesGiant,
            special_traits,
        )),
    );
    (
        OrbitalPoint::new(id, Some(orbit), AstronomicalObject::IcyBody(planet), orbits),
        moons,
    )
}

/// The mass of an ice giant in Earth's masses.
fn roll_mass(size: CelestialBodySize, rng: &mut SeededDiceRoller) -> f64 {
    if size == CelestialBodySize::Supergiant {
        // `roll * roll`, NOT `powf(2.0)`: release builds inline `powf(x, 2.0)`
        // as a multiplication while debug builds call libm `pow`, and the two
        // do not always round identically — see tests/determinism.rs.
        let roll = rng.roll(1, 1000, 200 - 1) as f64;
        roll * roll / 100.0
    } else {
        rng.roll(1, 1400, 200 - 1) as f64 / 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::galaxy::map::hex::types::SpaceCoordinates;
    use crate::galaxy::map::hex::GalacticHex;
    use crate::generator::types::GenerationSettings;
    use crate::system::contents::types::GasGiantArrangement;
    use crate::system::contents::utils::calculate_blackbody_temperature;
    use crate::system::star::types::{StarLuminosityClass, StarSpectralType};
    use crate::system::types::SystemGenContext;
    use crate::universe::Universe;
    use std::collections::BTreeSet;

    /// The kinds of belts and the sizes of planets that form around a star like the Sun, where it is this warm.
    fn what_forms_at(temperature: u32) -> BTreeSet<String> {
        let settings = GenerationSettings::default();
        let hex = GalacticHex::default();
        let coord = SpaceCoordinates::new(1, 2, 3);
        let ordinary = Vec::new();
        let system =
            SystemGenContext::new(0, &settings, coord, 0, &ordinary, &hex, Universe::default());
        let ctx = StarGenContext {
            system: &system,
            star_id: 0,
            star_name: "Made-up".into(),
            star_age: 4.6,
            star_mass: 1.0,
            star_luminosity: 1.0,
            star_type: StarSpectralType::G(2),
            star_class: StarLuminosityClass::V,
            star_traits: Vec::new(),
            primary_star_mass: 1.0,
            gas_giant_arrangement: GasGiantArrangement::NoGasGiant,
        };
        // At 1 AU from the Sun, a body without air has 278 K.
        let distance = (278.0 / f64::from(temperature)).powi(2);
        assert_eq!(calculate_blackbody_temperature(1.0, distance), temperature);
        (0..3_000)
            .map(|id| {
                let orbit = Some(Orbit::default());
                let (point, _moons) = IcyBodyDetails::generate_icy_body(
                    &ctx,
                    id,
                    0,
                    orbit,
                    distance,
                    Vec::new(),
                    &mut 10_000,
                    0,
                    false,
                    None,
                );
                match point.object {
                    AstronomicalObject::TelluricBody(body) | AstronomicalObject::IcyBody(body) => {
                        body.size.to_string()
                    }
                    AstronomicalObject::TelluricDisk(disk) | AstronomicalObject::IcyDisk(disk) => {
                        disk.details.to_string()
                    }
                    other => panic!("An icy orbit should not hold this: {other}"),
                }
            })
            .collect()
    }

    #[test]
    fn belts_of_ice_need_less_than_170_kelvin() {
        let (of_ice, of_rock) = (
            ["Frost Belt", "Comet Belt", "Shell"],
            ["Dust Belt", "Debris Belt", "Asteroid Belt"],
        );
        let (cold, warm) = (what_forms_at(169), what_forms_at(170));
        assert!(of_ice
            .iter()
            .all(|belt| cold.contains(*belt) && !warm.contains(*belt)));
        assert!(of_rock
            .iter()
            .all(|belt| warm.contains(*belt) && !cold.contains(*belt)));
    }

    #[test]
    fn large_icy_planets_need_less_than_321_kelvin() {
        let large = [
            CelestialBodySize::Large,
            CelestialBodySize::Giant,
            CelestialBodySize::Supergiant,
        ]
        .map(|size| size.to_string());
        let (cold, warm) = (what_forms_at(320), what_forms_at(321));
        assert!(large
            .iter()
            .all(|size| cold.contains(size) && !warm.contains(size)));
    }
}
