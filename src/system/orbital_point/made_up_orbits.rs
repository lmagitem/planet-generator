//! Completes the orbits of many made-up bodies and compares them with stored values.
//!
//! Whole galaxies hardly ever use some of the rules, such as those for the farthest moons or for a
//! system that went through a cataclysm. Here every input is drawn at random, and often from values
//! close to the limit between two rules, so that the rare rules are used as well.
//!
//! Each step has a stored value of its own. The steps are listed in the order in which an orbit goes
//! through them, so the first one that differs is where to look.
//!
//! When a rule changes on purpose, the failing test prints the new list to store.

use crate::galaxy::map::hex::types::SpaceCoordinates;
use crate::galaxy::map::hex::GalacticHex;
use crate::generator::types::GenerationSettings;
use crate::system::celestial_body::moon::types::MoonDistance;
use crate::system::celestial_body::telluric::TelluricBodyDetails;
use crate::system::celestial_body::traits::types::{
    TelluricAxialTiltDifference, TelluricGeologicActivity, TelluricRotationDifference,
    TideLockTarget,
};
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::types::{CelestialBodyDetails, CelestialBodySize};
use crate::system::celestial_body::CelestialBody;
use crate::system::contents::types::GasGiantArrangement;
use crate::system::orbital_point::generator::{
    complete_orbit_with_orbital_period, complete_orbit_with_rotation_and_axis,
};
use crate::system::orbital_point::types::{AstronomicalObject, Orbit};
use crate::system::orbital_point::OrbitalPoint;
use crate::system::star::types::{StarGenContext, StarLuminosityClass, StarSpectralType};
use crate::system::types::{CataclysmSeverity, SystemGenContext, SystemPeculiarity};
use crate::universe::Universe;
use crate::utils::conversion::ConversionUtils;
use crate::utils::made_up::{near, pick, Steps};
use seeded_dice_roller::SeededDiceRoller;
use std::rc::Rc;

const ORBITS: u32 = 60_000;

/// One hash for each step, over all orbits.
const STORED: &[(&str, u64)] = &[
    ("distance", 0xcb30a239863e64c1),
    ("period", 0xad797cbc7e42b7bb),
    ("eccentricity", 0xcd14a366449691ef),
    ("separation", 0xae3a2a81e6e7a143),
    ("rotation", 0x7a76e406a370d139),
    ("day length", 0xbdf9066996e78f5c),
    ("axial tilt", 0xe553a73debcdf4a7),
    ("inclination", 0xb6d997fe9f3f28df),
    ("peculiarities", 0x436e44f6c42deef7),
    ("everything", 0xc555f6c42b0e53b6),
];

fn made_up_star<'a>(
    system: &'a SystemGenContext<'a>,
    rng: &mut SeededDiceRoller,
) -> StarGenContext<'a> {
    StarGenContext {
        system,
        star_id: 1,
        star_name: Rc::from("Made-up"),
        star_age: near(rng, &[0.1, 2.0, 5.0, 10.0]) as f32,
        star_mass: near(rng, &[0.1, 0.5, 1.0, 2.0, 10.0]),
        star_luminosity: 1.0,
        star_type: StarSpectralType::G(2),
        star_class: StarLuminosityClass::V,
        star_traits: Vec::new(),
        primary_star_mass: 1.0,
        gas_giant_arrangement: pick(
            rng,
            &[
                GasGiantArrangement::NoGasGiant,
                GasGiantArrangement::ConventionalGasGiant,
                GasGiantArrangement::EccentricGasGiant,
                GasGiantArrangement::EpistellarGasGiant,
            ],
        ),
    }
}

fn made_up_size(rng: &mut SeededDiceRoller) -> CelestialBodySize {
    pick(
        rng,
        &[
            CelestialBodySize::Puny,
            CelestialBodySize::Tiny,
            CelestialBodySize::Small,
            CelestialBodySize::Standard,
            CelestialBodySize::Large,
            CelestialBodySize::Giant,
            CelestialBodySize::Supergiant,
            CelestialBodySize::Hypergiant,
        ],
    )
}

fn made_up_moon_distance(rng: &mut SeededDiceRoller) -> MoonDistance {
    pick(
        rng,
        &[
            MoonDistance::Any,
            MoonDistance::Ring,
            MoonDistance::BeforeMajor,
            MoonDistance::Close,
            MoonDistance::MajorPlanetClose,
            MoonDistance::MajorGiantClose,
            MoonDistance::Medium,
            MoonDistance::MediumOrFar,
            MoonDistance::Far,
        ],
    )
}

/// Mostly the ones that change how a body turns.
fn made_up_peculiarities(rng: &mut SeededDiceRoller) -> Vec<CelestialBodySpecialTrait> {
    (0..pick(rng, &[0, 0, 1, 1, 2, 3]))
        .map(|_| {
            pick(
                rng,
                &[
                    CelestialBodySpecialTrait::NoPeculiarity,
                    CelestialBodySpecialTrait::SpecificGeologicActivity(
                        TelluricGeologicActivity::GeologicallyDead,
                    ),
                    CelestialBodySpecialTrait::TideLocked(TideLockTarget::Orbited),
                    CelestialBodySpecialTrait::UnusualRotation(TelluricRotationDifference::Fast),
                    CelestialBodySpecialTrait::UnusualRotation(TelluricRotationDifference::Slow),
                    CelestialBodySpecialTrait::UnusualAxialTilt(
                        TelluricAxialTiltDifference::Minimal,
                    ),
                    CelestialBodySpecialTrait::UnusualAxialTilt(
                        TelluricAxialTiltDifference::Extreme,
                    ),
                ],
            )
        })
        .collect()
}

/// Something without a mass, such as a ring, comes up now and then.
fn made_up_moons(rng: &mut SeededDiceRoller) -> Vec<OrbitalPoint> {
    (0..pick(rng, &[0, 0, 1, 2, 3]))
        .map(|id| {
            let mass = near(rng, &[0.0001, 0.0123, 0.1]);
            let size = pick(
                rng,
                &[
                    CelestialBodySize::Puny,
                    CelestialBodySize::Tiny,
                    CelestialBodySize::Small,
                ],
            );
            let details = CelestialBodyDetails::Telluric(TelluricBodyDetails::default());
            let name = Rc::from("Made-up moon");
            let moon = CelestialBody::new(None, id, name, mass, 0.3, 3.0, 0.1, 0, 0, size, details);
            let object = match rng.gen_range(0..6) {
                0 => AstronomicalObject::Void,
                1 => AstronomicalObject::IcyBody(moon),
                _ => AstronomicalObject::TelluricBody(moon),
            };
            let orbit = Orbit {
                average_distance: near(rng, &[0.0005, 0.0026, 0.01]),
                orbital_period: near(rng, &[1.0, 27.0, 300.0]) as f32,
                ..Default::default()
            };
            OrbitalPoint::new(id, Some(orbit), object, Vec::new())
        })
        .collect()
}

/// The orbit after the first half, the orbit after the second half and the peculiarities.
fn made_up_orbit(
    id: u32,
    systems: &[SystemGenContext],
) -> (Orbit, Orbit, Vec<CelestialBodySpecialTrait>) {
    let rng = &mut SeededDiceRoller::new("made-up-orbits", &id.to_string());
    let ctx = made_up_star(&systems[id as usize % systems.len()], rng);
    let is_moon = rng.gen_bool();
    let mass = near(rng, &[0.001, 0.1, 1.0, 10.0, 300.0]);
    let radius = near(rng, &[0.1, 0.3, 1.0, 3.0, 11.0]);
    let size = made_up_size(rng);
    let is_gas_giant = !is_moon && rng.gen_bool();
    let temperature = pick(rng, &[50, 169, 170, 171, 400]);
    let given_orbit = Some(Orbit {
        primary_body_id: 1,
        id: Some(id),
        average_distance_from_system_center: rng.gen_range(0.0..50.0),
        ..Default::default()
    });
    let (distance, orbited_mass, orbited_period, moon_distance, moons) = if is_moon {
        (
            near(rng, &[0.0005, 0.002, 0.01, 0.05]),
            near(rng, &[1.0, 17.0, 318.0]),
            Some(near(rng, &[10.0, 365.0, 4000.0]) as f32),
            made_up_moon_distance(rng),
            Vec::new(),
        )
    } else {
        (
            near(rng, &[0.05, 0.2, 0.4, 1.0, 5.0, 30.0]),
            ConversionUtils::solar_mass_to_earth_mass(ctx.star_mass),
            None,
            MoonDistance::Any,
            made_up_moons(rng),
        )
    };
    let mut special_traits = made_up_peculiarities(rng);
    let first_half = complete_orbit_with_orbital_period(
        ctx.system.coord,
        ctx.system.system_index,
        ctx.star_id,
        orbited_mass,
        ctx.gas_giant_arrangement,
        id,
        &given_orbit,
        distance,
        given_orbit
            .as_ref()
            .map_or(0.0, |orbit| orbit.average_distance_from_system_center),
        is_gas_giant,
        temperature,
        mass,
        size,
        is_moon,
        ctx.settings(),
    );
    let second_half = complete_orbit_with_rotation_and_axis(
        ctx.system.coord,
        ctx.system.system_index,
        ctx.star_id,
        ctx.star_age,
        orbited_mass,
        orbited_period,
        ctx.gas_giant_arrangement,
        ctx.system.system_traits,
        id,
        &Some(first_half.clone()),
        distance,
        is_gas_giant,
        temperature,
        mass,
        radius,
        size,
        &mut special_traits,
        &moons,
        is_moon,
        moon_distance,
        ctx.settings(),
    );
    (first_half, second_half, special_traits)
}

#[test]
fn made_up_orbits_match_the_stored_values() {
    let settings = GenerationSettings {
        seed: Rc::from("made-up-orbits"),
        ..Default::default()
    };
    let hex = GalacticHex::default();
    let peculiarities = [
        vec![],
        vec![],
        vec![],
        vec![SystemPeculiarity::CarbonRich],
        vec![SystemPeculiarity::Cataclysm(CataclysmSeverity::Minor)],
        vec![SystemPeculiarity::Cataclysm(CataclysmSeverity::Major)],
        vec![SystemPeculiarity::Cataclysm(CataclysmSeverity::Extreme)],
        vec![
            SystemPeculiarity::CarbonRich,
            SystemPeculiarity::Cataclysm(CataclysmSeverity::Ultimate),
        ],
    ];
    let systems: Vec<SystemGenContext> = peculiarities
        .iter()
        .map(|traits| {
            SystemGenContext::new(
                0,
                &settings,
                SpaceCoordinates::new(1, 2, 3),
                0,
                traits,
                &hex,
                Universe::default(),
            )
        })
        .collect();

    let mut steps = Steps::default();
    for id in 0..ORBITS {
        let (first_half, orbit, special_traits) = made_up_orbit(id, &systems);
        steps.add(
            "distance",
            &(
                orbit.average_distance,
                orbit.average_distance_from_system_center,
            ),
        );
        steps.add("period", &orbit.orbital_period);
        steps.add("eccentricity", &orbit.eccentricity);
        steps.add("separation", &(orbit.min_separation, orbit.max_separation));
        steps.add("rotation", &orbit.rotation);
        steps.add("day length", &orbit.day_length);
        steps.add("axial tilt", &orbit.axial_tilt);
        steps.add("inclination", &orbit.inclination);
        steps.add("peculiarities", &special_traits);
        steps.add("everything", &(first_half, orbit));
    }
    steps.assert_stored(STORED);
}
