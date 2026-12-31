//! How a body turns around itself: the tides that slow it down, its rotation and the length of its
//! day.

use crate::system::celestial_body::moon::generator::get_major_moons;
use crate::system::celestial_body::traits::types::TelluricRotationDifference;
use crate::system::celestial_body::traits::types::TideLockTarget;
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::types::CelestialBodySize;
use crate::system::orbital_point::generator::{OrbitingBody, Primary};
use crate::system::orbital_point::types::AstronomicalObject;
use crate::system::orbital_point::types::Orbit;
use crate::system::orbital_point::OrbitalPoint;
use crate::utils::conversion::ConversionUtils;
use crate::utils::math::MathUtils;
use seeded_dice_roller::SeededDiceRoller;

/// How strongly the tides have slowed the body down since it formed.
pub(super) fn calculate_tidal_braking(body: &OrbitingBody, moons: &[OrbitalPoint]) -> u32 {
    let star_age = f64::from(body.ctx.star_age);
    if body.is_moon() {
        calculate_moon_tidal_braking(
            body.radius,
            body.primary_mass(),
            body.distance,
            star_age,
            body.mass,
        )
    } else {
        calculate_planet_tidal_braking(
            body.radius,
            body.primary_mass(),
            body.distance,
            star_age,
            body.mass,
            &moons
                .iter()
                .filter_map(mass_and_distance)
                .collect::<Vec<_>>(),
        )
    }
}

/// The mass of a moon in Earth masses, and its distance to its planet in Earth diameters.
fn mass_and_distance(moon: &OrbitalPoint) -> Option<(f64, f64)> {
    let (AstronomicalObject::TelluricBody(body)
    | AstronomicalObject::IcyBody(body)
    | AstronomicalObject::GaseousBody(body)) = &moon.object
    else {
        return None;
    };
    let orbit = moon.own_orbit.as_ref();
    let distance = orbit.map_or(0.0, |orbit| orbit.average_distance);
    let distance = ConversionUtils::astronomical_units_to_earth_diameters(distance);
    Some((body.mass, distance))
}

/// The star and the moons of a planet both slow it down.
fn calculate_planet_tidal_braking(
    planet_radius_in_earth_radii: f64,
    star_mass_in_earth_masses: f64,
    orbit_distance: f64,
    system_age_in_billion_years: f64,
    planet_mass_in_earth_masses: f64,
    moons_masses_and_orbit: &[(f64, f64)],
) -> u32 {
    let star_mass_in_solar_masses =
        ConversionUtils::earth_mass_to_solar_mass(star_mass_in_earth_masses);

    // Tidal Force by Star
    let tidal_force_star = 0.3 * (star_mass_in_solar_masses * planet_radius_in_earth_radii.powi(4))
        / (planet_mass_in_earth_masses * orbit_distance.powi(3));

    // Tidal Force by Moons
    let tidal_force_moons_squared: f64 = moons_masses_and_orbit
        .iter()
        .map(|(moon_mass, moon_orbit_radius_in_earth_diameter)| {
            if MathUtils::does_f64_equal_zero(*moon_mass)
                || MathUtils::does_f64_equal_zero(*moon_orbit_radius_in_earth_diameter)
            {
                return 0.0;
            }
            (1_550_000.0 * (moon_mass * planet_radius_in_earth_radii.powi(4))
                / (planet_mass_in_earth_masses * moon_orbit_radius_in_earth_diameter.powi(3)))
            .powi(2)
        })
        .sum();

    // Total Tidal Effect
    let total_tidal_effect = (0.383 * system_age_in_billion_years * planet_mass_in_earth_masses
        / planet_radius_in_earth_radii.powi(5))
        * (tidal_force_star.powi(2) + tidal_force_moons_squared);

    total_tidal_effect.round() as u32
}

/// Only its planet slows a moon down, the star does not count.
fn calculate_moon_tidal_braking(
    moon_radius_in_earth_radii: f64,
    planet_mass_in_earth_masses: f64,
    moon_orbit_radius_in_astronomical_units: f64,
    system_age_in_billion_years: f64,
    moon_mass_in_earth_masses: f64,
) -> u32 {
    let moon_orbit_radius_in_earth_diameters =
        ConversionUtils::astronomical_units_to_earth_diameters(
            moon_orbit_radius_in_astronomical_units,
        );

    // Tidal Force by Planet on Moon
    let tidal_force_planet = 1_550_000.0
        * (planet_mass_in_earth_masses * moon_radius_in_earth_radii.powi(4))
        / (moon_mass_in_earth_masses * moon_orbit_radius_in_earth_diameters.powi(3));

    // Total Tidal Effect on Moon
    let total_tidal_effect = (0.383 * system_age_in_billion_years * moon_mass_in_earth_masses
        / moon_radius_in_earth_radii.powi(5))
        * (tidal_force_planet.powi(2));

    total_tidal_effect.round() as u32
}

/// Generates how long the body takes to turn around itself, in terran days.
///
/// The number is negative when the body turns the other way. That and a tide lock are peculiarities.
pub(super) fn generate_rotation(
    body: &OrbitingBody,
    orbit: &Orbit,
    tidal_braking: u32,
    moons: &[OrbitalPoint],
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
) -> f32 {
    let mut rng = body.dice("rot");
    let mut rotation = if tidal_braking < 50 {
        generate_free_rotation(body.size, tidal_braking, special_traits, &mut rng)
    } else {
        // Tides this strong have stopped the body.
        f32::INFINITY
    };
    if rotation >= orbit.orbital_period {
        rotation = generate_tide_lock(body, orbit, moons, special_traits, &mut rng);
    }

    let retrograde_from = if body.is_moon() { 17 } else { 13 };
    if rng.roll(3, 6, 0) >= retrograde_from {
        special_traits.push(CelestialBodySpecialTrait::UnusualRotation(
            TelluricRotationDifference::Retrograde,
        ));
        rotation = -rotation;
    }

    if special_traits.is_empty() {
        special_traits.push(CelestialBodySpecialTrait::NoPeculiarity);
    } else if special_traits.len() > 1 {
        special_traits.retain(|t| *t != CelestialBodySpecialTrait::NoPeculiarity);
    }
    rotation
}

/// Generates how long a body that is not tide-locked takes to turn around itself, in terran days.
///
/// Small bodies turn more slowly. The peculiarities for a fast or slow rotation shape the result, and
/// come off the list.
fn generate_free_rotation(
    size: CelestialBodySize,
    tidal_braking: u32,
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
    rng: &mut SeededDiceRoller,
) -> f32 {
    let is_fast = take_rotation(special_traits, TelluricRotationDifference::Fast);
    let is_slow = take_rotation(special_traits, TelluricRotationDifference::Slow);

    let mut hours = rng.roll(3, 500, 297) as f32 / 100.0;
    if is_fast {
        hours /= 2.0;
    }
    let is_slow = is_slow || hours >= 16.0;

    let size_modifier = match size {
        CelestialBodySize::Hypergiant | CelestialBodySize::Supergiant => 0.0,
        CelestialBodySize::Giant | CelestialBodySize::Large => 6.0,
        CelestialBodySize::Standard => 10.0,
        CelestialBodySize::Small => 14.0,
        CelestialBodySize::Tiny => 18.0,
        CelestialBodySize::Puny => 22.0,
    };
    hours += size_modifier + tidal_braking as f32;
    if !is_slow && hours < 36.0 {
        return hours / 24.0;
    }

    let factor = match rng.roll(2, 6, 0) {
        ..=6 => return hours / 24.0,
        7 => 2.0,
        8 => 5.0,
        9 => 10.0,
        10 => 20.0,
        11 => 50.0,
        _ => 100.0,
    };
    let days = rng.roll(1, 6, 0) as f32 * factor;
    // Up to half a day more or less, so that not all slow worlds turn in whole days.
    days + (rng.roll(1, 101, -1) as f32 - 50.0) / 100.0
}

/// Takes a peculiarity of the rotation off the list, and says whether it was there.
fn take_rotation(
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
    difference: TelluricRotationDifference,
) -> bool {
    let before = special_traits.len();
    special_traits.retain(|t| *t != CelestialBodySpecialTrait::UnusualRotation(difference));
    special_traits.len() < before
}

/// Tide-locks the body: to its closest major moon if it is a planet that has one, otherwise to the
/// body it orbits. Returns the rotation that follows, in terran days.
///
/// On a stretched orbit, the body may instead turn three times while it goes around twice, as
/// Mercury does.
fn generate_tide_lock(
    body: &OrbitingBody,
    orbit: &Orbit,
    moons: &[OrbitalPoint],
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
    rng: &mut SeededDiceRoller,
) -> f32 {
    let closest_major_moon = get_major_moons(moons)
        .filter(|_| !body.is_gas_giant)
        .filter_map(|moon| moon.own_orbit.as_ref())
        .min_by(|a, b| a.average_distance.total_cmp(&b.average_distance));

    let is_resonant = f64::from(orbit.eccentricity) >= 0.1 && rng.roll(3, 6, 0) >= 16;
    let (rotation, peculiarity) = if is_resonant {
        (
            2.0 / 3.0 * orbit.orbital_period,
            CelestialBodySpecialTrait::UnusualRotation(TelluricRotationDifference::Resonant),
        )
    } else if let Some(moon_orbit) = closest_major_moon {
        (
            moon_orbit.orbital_period,
            CelestialBodySpecialTrait::TideLocked(TideLockTarget::Satellite),
        )
    } else {
        (
            orbit.orbital_period,
            CelestialBodySpecialTrait::TideLocked(TideLockTarget::Orbited),
        )
    };
    if !special_traits.contains(&peculiarity) {
        special_traits.push(peculiarity);
    }
    rotation
}

/// The time between two sunrises, in terran days. For a moon, the period of its planet counts: that
/// is how long it takes both to go around the star.
pub(super) fn calculate_day_length(body: &OrbitingBody, orbit: &Orbit) -> f32 {
    let year = match body.around {
        Primary::Planet { orbital_period, .. } => orbital_period,
        Primary::Star => orbit.orbital_period,
    };
    if year == orbit.rotation {
        // The same side always faces the star.
        f32::INFINITY
    } else {
        (year * orbit.rotation) / (year - orbit.rotation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_moon_tidal_braking_earth_moon() {
        // The real Moon. Its orbit of 0.00257 AU is about 30.14 Earth DIAMETERS, the unit that
        // the formula expects, and not Earth radii.
        let moon_radius_in_earth_radii = 0.2725; // Moon
        let planet_mass_in_earth_masses = 1.0; // Earth
        let moon_orbit_radius_in_astronomical_units = 0.00257; // Moon
        let system_age_in_billion_years = 4.5;
        let moon_mass_in_earth_masses = 0.0123; // Moon

        let tidal_braking = calculate_moon_tidal_braking(
            moon_radius_in_earth_radii,
            planet_mass_in_earth_masses,
            moon_orbit_radius_in_astronomical_units,
            system_age_in_billion_years,
            moon_mass_in_earth_masses,
        );

        // Hand-computed with the distance in Earth diameters (30.139):
        // tidal_force = 1_550_000 * 0.2725^4 / (0.0123 * 30.139^3) ~= 25.38,
        // total = (0.383 * 4.5 * 0.0123 / 0.2725^5) * 25.38^2 ~= 9088.
        assert!(
            (tidal_braking as f64 - 9088.0).abs() / 9088.0 < 0.01,
            "Moon tidal braking should use Earth diameters (expected ~9088, got {tidal_braking})"
        );
    }

    #[test]
    fn test_calculate_planet_tidal_braking_earth_moon() {
        let planet_radius_in_earth_radii = 1.0; // Earth
        let star_mass_in_earth_masses = 333000.0; // Sun
        let orbit_distance = 1.0; // 1 AU
        let system_age_in_billion_years = 4.5;
        let planet_mass_in_earth_masses = 1.0; // Earth
        let moons_masses_and_radii = vec![(0.0123, 30.17)]; // Moon

        let tidal_braking = calculate_planet_tidal_braking(
            planet_radius_in_earth_radii,
            star_mass_in_earth_masses,
            orbit_distance,
            system_age_in_billion_years,
            planet_mass_in_earth_masses,
            &moons_masses_and_radii,
        );

        assert_eq!(tidal_braking, 1);
    }
}
