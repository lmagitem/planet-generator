//! How a body turns around itself: the tides that slow it down, its rotation and the length of its
//! day.

use crate::prelude::TelluricRotationDifference::Retrograde;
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
        let moons_masses_and_radii: Vec<(f64, f64)> = moons
            .iter()
            .map(|o| {
                if let AstronomicalObject::TelluricBody(moon)
                | AstronomicalObject::IcyBody(moon)
                | AstronomicalObject::GaseousBody(moon) = &o.object
                {
                    return (
                        moon.mass,
                        ConversionUtils::astronomical_units_to_earth_diameters(
                            o.own_orbit
                                .as_ref()
                                .map_or(0.0, |orbit| orbit.average_distance),
                        ),
                    );
                }
                (0.0, 0.0)
            })
            .collect::<Vec<(f64, f64)>>();
        calculate_planet_tidal_braking(
            body.radius,
            body.primary_mass(),
            body.distance,
            star_age,
            body.mass,
            moons_masses_and_radii,
        )
    }
}

fn calculate_planet_tidal_braking(
    planet_radius_in_earth_radii: f64,
    star_mass_in_earth_masses: f64,
    orbit_distance: f64,
    system_age_in_billion_years: f64,
    planet_mass_in_earth_masses: f64,
    moons_masses_and_orbit: Vec<(f64, f64)>,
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

pub(super) fn generate_rotation(
    body: &OrbitingBody,
    this_orbit: &Orbit,
    tidal_braking: u32,
    moons: &[OrbitalPoint],
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
) -> f32 {
    let mut rng = body.dice("rot");
    let size = body.size;

    let mut rotation = 0.0;
    if tidal_braking >= 50 {
        tide_lock_given_body(
            body,
            this_orbit,
            moons,
            special_traits,
            &mut rng,
            &mut rotation,
        );
    } else {
        let modifier = if size == CelestialBodySize::Giant || size == CelestialBodySize::Large {
            6
        } else if size == CelestialBodySize::Standard {
            10
        } else if size == CelestialBodySize::Small {
            14
        } else if size == CelestialBodySize::Tiny {
            18
        } else if size == CelestialBodySize::Puny {
            22
        } else {
            0
        };

        let mut unusually_slow_rotation = false;
        let mut roll = rng.roll(3, 500, 297) as f32 / 100.0;

        roll = if special_traits.contains(&CelestialBodySpecialTrait::UnusualRotation(
            TelluricRotationDifference::Fast,
        )) {
            special_traits.retain(|t| {
                *t != CelestialBodySpecialTrait::UnusualRotation(TelluricRotationDifference::Fast)
            });
            roll / 2.0
        } else {
            roll
        };
        if roll >= 16.0
            || special_traits.contains(&CelestialBodySpecialTrait::UnusualRotation(
                TelluricRotationDifference::Slow,
            ))
        {
            special_traits.retain(|t| {
                *t != CelestialBodySpecialTrait::UnusualRotation(TelluricRotationDifference::Slow)
            });
            unusually_slow_rotation = true
        }
        roll += modifier as f32 + tidal_braking as f32;
        if roll >= 36.0 {
            unusually_slow_rotation = true
        }

        rotation = roll / 24.0;

        if unusually_slow_rotation {
            let slow_roll = rng.roll(2, 6, 0);

            if slow_roll == 7 {
                rotation = rng.roll(1, 6, 0) as f32 * 2.0
            } else if slow_roll == 8 {
                rotation = rng.roll(1, 6, 0) as f32 * 5.0
            } else if slow_roll == 9 {
                rotation = rng.roll(1, 6, 0) as f32 * 10.0
            } else if slow_roll == 10 {
                rotation = rng.roll(1, 6, 0) as f32 * 20.0
            } else if slow_roll == 11 {
                rotation = rng.roll(1, 6, 0) as f32 * 50.0
            } else if slow_roll == 12 {
                rotation = rng.roll(1, 6, 0) as f32 * 100.0
            }
            if slow_roll > 6 {
                // Up to half a day more or less, so that not all slow worlds turn in whole days.
                rotation += (rng.roll(1, 101, -1) as f32 - 50.0) / 100.0;
            }
        }

        if rotation >= this_orbit.orbital_period {
            tide_lock_given_body(
                body,
                this_orbit,
                moons,
                special_traits,
                &mut rng,
                &mut rotation,
            );
        }
    }

    let retrograde_roll = rng.roll(3, 6, 0);
    rotation = if !body.is_moon() && retrograde_roll >= 13 || retrograde_roll >= 17 {
        special_traits.push(CelestialBodySpecialTrait::UnusualRotation(Retrograde));
        -rotation
    } else {
        rotation
    };

    if special_traits.is_empty() {
        special_traits.push(CelestialBodySpecialTrait::NoPeculiarity);
    } else if special_traits.len() > 1 {
        special_traits.retain(|t| *t != CelestialBodySpecialTrait::NoPeculiarity);
    }

    rotation
}

/// Tide-lock the given body, to its closest major moon if it's a planet that has one, to the body it orbits instead if not..
fn tide_lock_given_body(
    body: &OrbitingBody,
    this_orbit: &Orbit,
    moons: &[OrbitalPoint],
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
    rng: &mut SeededDiceRoller,
    rotation: &mut f32,
) {
    let orbital_period = this_orbit.orbital_period;
    let closest_major_moon = if body.is_gas_giant {
        None
    } else {
        get_major_moons(moons).min_by(|a, b| {
            a.own_orbit
                .clone()
                .unwrap_or_default()
                .average_distance
                .partial_cmp(&b.own_orbit.clone().unwrap_or_default().average_distance)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    };
    let moon_period;

    let mut to_add = if let Some(major_moon) = closest_major_moon {
        moon_period = major_moon
            .own_orbit
            .clone()
            .unwrap_or_default()
            .orbital_period;
        CelestialBodySpecialTrait::TideLocked(TideLockTarget::Satellite)
    } else {
        moon_period = 0.0;
        CelestialBodySpecialTrait::TideLocked(TideLockTarget::Orbited)
    };

    if f64::from(this_orbit.eccentricity) >= 0.1 {
        if rng.roll(3, 6, 0) >= 16 {
            to_add =
                CelestialBodySpecialTrait::UnusualRotation(TelluricRotationDifference::Resonant);
            *rotation = 2.0 / 3.0 * orbital_period;
        }
    }

    if to_add == CelestialBodySpecialTrait::TideLocked(TideLockTarget::Satellite) {
        *rotation = moon_period;
    } else if to_add == CelestialBodySpecialTrait::TideLocked(TideLockTarget::Orbited) {
        *rotation = orbital_period;
    }

    if !special_traits.contains(&to_add) {
        special_traits.push(to_add);
    }
}

/// The time between two sunrises. For a moon, the period of its planet counts: that is how long it
/// takes both to go around the star.
pub(super) fn calculate_day_length(body: &OrbitingBody, this_orbit: &Orbit) -> f32 {
    let sidereal_period: f32 = match body.around {
        Primary::Planet { orbital_period, .. } => orbital_period,
        Primary::Star => this_orbit.orbital_period,
    };
    let day_length = if sidereal_period == this_orbit.rotation {
        f32::INFINITY
    } else {
        (sidereal_period * this_orbit.rotation) / (sidereal_period - this_orbit.rotation)
    };
    day_length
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
            moons_masses_and_radii,
        );

        assert_eq!(tidal_braking, 1);
    }
}
