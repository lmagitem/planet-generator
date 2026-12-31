use crate::system::celestial_body::moon::types::MoonDistance;
use crate::system::celestial_body::traits::types::TelluricAxialTiltDifference;
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::types::CelestialBodySize;
use crate::system::contents::types::GasGiantArrangement;
use crate::system::orbital_point::rotation::{
    calculate_day_length, calculate_tidal_braking, generate_rotation,
};
use crate::system::orbital_point::types::Orbit;
use crate::system::orbital_point::OrbitalPoint;
use crate::system::star::types::StarGenContext;
use crate::system::types::CataclysmSeverity;
use crate::system::types::SystemPeculiarity;
use crate::utils::conversion::ConversionUtils;
use seeded_dice_roller::SeededDiceRoller;
use std::ops::Range;

/// A planet or a moon whose orbit is being generated.
pub(crate) struct OrbitingBody<'a> {
    pub ctx: &'a StarGenContext<'a>,
    pub id: u32,
    /// The average distance to what it turns around, in astronomical units.
    pub distance: f64,
    /// In Earth masses.
    pub mass: f64,
    /// In Earth radii.
    pub radius: f64,
    pub size: CelestialBodySize,
    pub is_gas_giant: bool,
    /// In kelvins.
    pub blackbody_temperature: u32,
    pub around: Primary,
}

/// What a body turns around.
#[derive(Clone, Copy)]
pub(crate) enum Primary {
    /// The star of the context.
    Star,
    /// The planet of a moon.
    Planet {
        /// In Earth masses.
        mass: f64,
        /// How long the planet itself takes to go around its star, in terran days.
        orbital_period: f32,
        /// The group of moons that the moon belongs to.
        moon_distance: MoonDistance,
    },
}

impl OrbitingBody<'_> {
    pub(super) fn is_moon(&self) -> bool {
        matches!(self.around, Primary::Planet { .. })
    }

    /// The mass of what the body turns around, in Earth masses.
    pub(super) fn primary_mass(&self) -> f64 {
        match self.around {
            Primary::Star => ConversionUtils::solar_mass_to_earth_mass(self.ctx.star_mass),
            Primary::Planet { mass, .. } => mass,
        }
    }

    /// The dice of one step in the generation of the orbit.
    pub(super) fn dice(&self, step: &str) -> SeededDiceRoller {
        self.ctx.body_dice(self.id, step)
    }
}

/// Calculates the orbital period between two bodies.
///
/// # Arguments
///
/// * `orbital_radius` - The orbital radius between the two bodies in astronomical units (AU).
/// * `mass1` - The mass of the first body in solar masses.
/// * `mass2` - The mass of the second body in solar masses.
///
/// # Returns
///
/// The orbital period in days.
pub fn calculate_orbital_period(orbital_radius: f64, mass1: f64, mass2: f64) -> f64 {
    let combined_mass = mass1 + mass2;
    // Explicit cube, NOT `powf(3.0)`: release builds expand `powf(x, 3.0)` into
    // inlined multiplications while debug builds call libm `pow`, and the two
    // round differently for about a quarter of all inputs — that made generated
    // output depend on the build profile (see tests/determinism.rs).
    let radius_cubed = orbital_radius * orbital_radius * orbital_radius;
    let period_in_years = (radius_cubed / combined_mass).sqrt();
    period_in_years * 365.256
}

/// Calculates the orbital period between two bodies with masses given in Earth masses.
///
/// # Arguments
///
/// * `orbital_radius` - The orbital radius between the two bodies in astronomical units (AU).
/// * `mass1_earth_masses` - The mass of the first body in Earth masses.
/// * `mass2_earth_masses` - The mass of the second body in Earth masses.
///
/// # Returns
///
/// The orbital period in days.
pub fn calculate_orbital_period_from_earth_masses(
    orbital_radius: f64,
    mass1_earth_masses: f64,
    mass2_earth_masses: f64,
) -> f64 {
    calculate_orbital_period(
        orbital_radius,
        ConversionUtils::earth_mass_to_solar_mass(mass1_earth_masses),
        ConversionUtils::earth_mass_to_solar_mass(mass2_earth_masses),
    )
}

/// Generates the first half of an orbit: how long a turn takes and how stretched the path is.
///
/// `given_orbit` holds the ids, the zone, and how far what the body turns around is from the center
/// of the system.
///
/// The moons of a planet depend on this half, and [`generate_turning`] depends on the moons.
pub(crate) fn generate_path(body: &OrbitingBody, given_orbit: Orbit) -> Orbit {
    let orbital_period =
        calculate_orbital_period_from_earth_masses(body.distance, body.primary_mass(), body.mass);
    let eccentricity = generate_eccentricity(body);
    // The body gets this much closer and farther than the average, as a share of the distance.
    let stretch = if eccentricity < 0.001 {
        0.0
    } else {
        eccentricity
    };
    Orbit {
        average_distance: body.distance,
        average_distance_from_system_center: body.distance
            + given_orbit.average_distance_from_system_center,
        orbital_period: orbital_period as f32,
        eccentricity: eccentricity as f32,
        min_separation: (1.0 - stretch) * body.distance,
        max_separation: (1.0 + stretch) * body.distance,
        ..given_orbit
    }
}

/// Generates the second half of an orbit: how the body turns around itself, and how its axis and
/// its orbit are tilted.
///
/// `path` is the result of [`generate_path`], and `moons` are the moons of the body itself.
pub(crate) fn generate_turning(
    body: &OrbitingBody,
    path: Orbit,
    moons: &[OrbitalPoint],
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
) -> Orbit {
    // Each step sees the peculiarities that the steps before it have left on the list.
    let mut orbit = path;
    let tidal_braking = calculate_tidal_braking(body, moons);
    orbit.rotation = generate_rotation(body, &orbit, tidal_braking, moons, special_traits);
    orbit.day_length = calculate_day_length(body, &orbit);
    orbit.axial_tilt = generate_axial_tilt(body, special_traits);
    orbit.inclination = generate_inclination(body, special_traits);
    orbit
}

/// Generates how stretched the path is, from 0 for a circle to 0.8.
///
/// The orbits are rounder for all planets of a system with a conventional gas giant, for cold gas
/// giants in an eccentric arrangement, and for all moons but the smallest.
fn generate_eccentricity(body: &OrbitingBody) -> f64 {
    let mut rng = body.dice("ect");
    let arrangement = body.ctx.gas_giant_arrangement;
    let modifier = if !body.is_moon() && arrangement == GasGiantArrangement::ConventionalGasGiant {
        -6
    } else if body.is_gas_giant
        && arrangement == GasGiantArrangement::EccentricGasGiant
        && body.blackbody_temperature < 170
    {
        -4
    } else if body.is_moon() && body.size != CelestialBodySize::Puny {
        -2
    } else {
        0
    };
    let eccentricity = match rng.roll(3, 6, modifier) {
        ..=3 => 0.0,
        4..=6 => 0.05,
        7..=9 => 0.1,
        10..=11 => 0.15,
        12 => 0.2,
        13 => 0.3,
        14 => 0.4,
        15 => 0.5,
        16 => 0.6,
        17 => 0.7,
        _ => 0.8,
    };
    (eccentricity + rng.roll(1, 11, -6) as f64 * 0.01).clamp(0.0, 0.8)
}

/// Generates how far the axis leans over, from 0 to about 90 degrees.
fn generate_axial_tilt(body: &OrbitingBody, special_traits: &[CelestialBodySpecialTrait]) -> f32 {
    let mut rng = body.dice("axt");
    let has_tilt = |difference| {
        special_traits.contains(&CelestialBodySpecialTrait::UnusualAxialTilt(difference))
    };
    let modifier = if has_tilt(TelluricAxialTiltDifference::Minimal) {
        -10
    } else if has_tilt(TelluricAxialTiltDifference::Extreme) {
        18
    } else {
        0
    };
    let tens = match rng.roll(3, 6, modifier) {
        ..=6 => 0.0,
        7..=9 => 10.0,
        10..=12 => 20.0,
        13..=14 => 30.0,
        15..=16 => 40.0,
        _ => match rng.roll(1, 6, 0) {
            ..=2 => 50.0,
            3..=4 => 60.0,
            5 => 70.0,
            _ => 80.0,
        },
    };
    let degrees = tens + rng.roll(2, 6, -2) as f32;
    let hundredths = rng.roll(1, 101, -51) as f32;
    (degrees + hundredths / 100.0).max(0.0)
}

/// Generates the angle between the orbit and the plane in which most bodies move, in degrees.
///
/// Above 90 degrees, the body goes around the other way. That is a peculiarity, more common among
/// small bodies and after a cataclysm.
fn generate_inclination(
    body: &OrbitingBody,
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
) -> f32 {
    let mut rng = body.dice("incl");
    let (size_modifier, retrograde_modifier) = match body.size {
        CelestialBodySize::Hypergiant
        | CelestialBodySize::Supergiant
        | CelestialBodySize::Giant => (0, 0),
        CelestialBodySize::Large => (1, 1),
        CelestialBodySize::Standard => (2, 2),
        CelestialBodySize::Small => (3, 3),
        CelestialBodySize::Tiny => (5, 5),
        CelestialBodySize::Puny => (8, 7),
    };
    let neighborhood_modifier = match body.around {
        Primary::Planet { moon_distance, .. } => match moon_distance {
            MoonDistance::Any | MoonDistance::Ring => 0,
            MoonDistance::BeforeMajor
            | MoonDistance::Close
            | MoonDistance::MajorPlanetClose
            | MoonDistance::MajorGiantClose => -6,
            MoonDistance::Medium | MoonDistance::MediumOrFar => 3,
            MoonDistance::Far => 12,
        },
        Primary::Star => match body.ctx.gas_giant_arrangement {
            GasGiantArrangement::ConventionalGasGiant => -3,
            GasGiantArrangement::NoGasGiant | GasGiantArrangement::EpistellarGasGiant => 0,
            GasGiantArrangement::EccentricGasGiant => 6,
        },
    };
    let system_traits = body.ctx.system.system_traits.iter();
    let cataclysm_modifier: i32 = system_traits
        .map(|peculiarity| match peculiarity {
            SystemPeculiarity::Cataclysm(CataclysmSeverity::Minor) => 6,
            SystemPeculiarity::Cataclysm(CataclysmSeverity::Major) => 8,
            SystemPeculiarity::Cataclysm(CataclysmSeverity::Extreme) => 10,
            SystemPeculiarity::Cataclysm(CataclysmSeverity::Ultimate) => 12,
            _ => 0,
        })
        .sum();

    let modifier = size_modifier + neighborhood_modifier + cataclysm_modifier;
    // In hundredths of a degree.
    let possible: Range<i32> = match rng.roll(3, 6, modifier) {
        ..=8 => 0..150,
        9..=11 => 100..500,
        12..=13 => 350..1000,
        14..=15 => 800..2500,
        16..=17 => 1500..5000,
        _ => match rng.roll(1, 6, 0) {
            ..=2 => 2500..5000,
            3..=4 => 2500..6000,
            5 => 2500..7000,
            _ => 2500..9000,
        },
    };
    let sides = possible.end.abs_diff(possible.start);
    let inclination = rng.roll(1, sides, possible.start - 1) as f32 / 100.0;

    if rng.roll(1, 100, retrograde_modifier + cataclysm_modifier) < 100 {
        return inclination;
    }
    special_traits.retain(|t| *t != CelestialBodySpecialTrait::NoPeculiarity);
    special_traits.push(CelestialBodySpecialTrait::RetrogradeOrbit);
    180.0 - inclination
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_moon_orbital_period() {
        let radius = 0.00257; // in AU
        let earth_mass = 1.0; // Earth mass
        let moon_mass = 0.0123; // Moon's mass in Earth masses
        let period = calculate_orbital_period_from_earth_masses(radius, earth_mass, moon_mass);
        assert!(
            (period - 27.32).abs() < 1.0,
            "The calculated period for the Moon is incorrect"
        );
    }

    #[test]
    fn test_ganymede_orbital_period() {
        let radius = 0.00716; // in AU
        let jupiter_mass = 317.8; // Jupiter's mass in Earth masses
        let ganymede_mass = 0.0248; // Ganymede's mass in Earth masses
        let period =
            calculate_orbital_period_from_earth_masses(radius, jupiter_mass, ganymede_mass);
        assert!(
            (period - 7.15).abs() < 0.1,
            "The calculated period for Ganymede is incorrect"
        );
    }

    #[test]
    fn test_titan_orbital_period() {
        let radius = 0.00817; // in AU
        let saturn_mass = 95.16; // Saturn's mass in Earth masses
        let titan_mass = 0.0225; // Titan's mass in Earth masses
        let period = calculate_orbital_period_from_earth_masses(radius, saturn_mass, titan_mass);
        assert!(
            (period - 15.94).abs() < 0.1,
            "The calculated period for Titan is incorrect"
        );
    }
}
