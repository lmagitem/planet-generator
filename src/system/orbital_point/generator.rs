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
use std::mem::discriminant;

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
    let (eccentricity, min_separation, max_separation) = generate_eccentricity(body);
    Orbit {
        average_distance: body.distance,
        average_distance_from_system_center: body.distance
            + given_orbit.average_distance_from_system_center,
        orbital_period: orbital_period as f32,
        eccentricity: eccentricity as f32,
        min_separation,
        max_separation,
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
    let mut orbit = path;
    let tidal_braking = calculate_tidal_braking(body, moons);
    orbit.rotation = generate_rotation(body, &orbit, tidal_braking, moons, special_traits);
    orbit.day_length = calculate_day_length(body, &orbit);
    orbit.axial_tilt = generate_axial_tilt(body, special_traits);
    orbit.inclination = generate_inclination(body, special_traits);
    orbit
}

fn generate_inclination(
    body: &OrbitingBody,
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
) -> f32 {
    let mut rng = body.dice("incl");
    let size = body.size;

    let mut modifier = if size == CelestialBodySize::Hypergiant
        || size == CelestialBodySize::Supergiant
        || size == CelestialBodySize::Giant
    {
        0
    } else if size == CelestialBodySize::Large {
        1
    } else if size == CelestialBodySize::Standard {
        2
    } else if size == CelestialBodySize::Small {
        3
    } else if size == CelestialBodySize::Tiny {
        5
    } else {
        8
    };
    modifier += match body.around {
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
    let mut retrograde_modifier = if size == CelestialBodySize::Hypergiant
        || size == CelestialBodySize::Supergiant
        || size == CelestialBodySize::Giant
    {
        0
    } else if size == CelestialBodySize::Large {
        1
    } else if size == CelestialBodySize::Standard {
        2
    } else if size == CelestialBodySize::Small {
        3
    } else if size == CelestialBodySize::Tiny {
        5
    } else {
        7
    };

    let system_traits = body.ctx.system.system_traits;
    if system_traits.len() > 0 {
        system_traits.iter().for_each(|t| {
            if discriminant(t)
                == discriminant(&SystemPeculiarity::Cataclysm(CataclysmSeverity::Major))
            {
                let to_apply = match t {
                    SystemPeculiarity::Cataclysm(CataclysmSeverity::Minor) => 6,
                    SystemPeculiarity::Cataclysm(CataclysmSeverity::Major) => 8,
                    SystemPeculiarity::Cataclysm(CataclysmSeverity::Extreme) => 10,
                    SystemPeculiarity::Cataclysm(CataclysmSeverity::Ultimate) => 12,
                    _ => 0,
                };
                modifier += to_apply;
                retrograde_modifier += to_apply;
            }
        });
    };
    let roll = rng.roll(3, 6, modifier);

    let mut inclination: f32;
    if roll <= 8 {
        inclination = rng.roll(1, 150, -1) as f32 / 100.0;
    } else if roll <= 11 {
        inclination = rng.roll(1, 500 - 100, 100 - 1) as f32 / 100.0;
    } else if roll <= 13 {
        inclination = rng.roll(1, 1000 - 350, 350 - 1) as f32 / 100.0;
    } else if roll <= 15 {
        inclination = rng.roll(1, 2500 - 800, 800 - 1) as f32 / 100.0;
    } else if roll <= 17 {
        inclination = rng.roll(1, 5000 - 1500, 1500 - 1) as f32 / 100.0;
    } else {
        inclination = {
            let second_roll = rng.roll(1, 6, 0);
            if second_roll <= 2 {
                rng.roll(1, 5000 - 2500, 2500 - 1) as f32 / 100.0
            } else if second_roll <= 4 {
                rng.roll(1, 6000 - 2500, 2500 - 1) as f32 / 100.0
            } else if second_roll <= 5 {
                rng.roll(1, 7000 - 2500, 2500 - 1) as f32 / 100.0
            } else {
                rng.roll(1, 9000 - 2500, 2500 - 1) as f32 / 100.0
            }
        };
    }
    if rng.roll(1, 100, retrograde_modifier) >= 100 {
        inclination = 180.0 - inclination;

        special_traits.push(CelestialBodySpecialTrait::RetrogradeOrbit);
        if special_traits.len() > 1 {
            special_traits.retain(|t| *t != CelestialBodySpecialTrait::NoPeculiarity);
        }
    }

    inclination
}

fn generate_axial_tilt(body: &OrbitingBody, special_traits: &[CelestialBodySpecialTrait]) -> f32 {
    let mut rng = body.dice("axt");

    let modifier = if special_traits.contains(&CelestialBodySpecialTrait::UnusualAxialTilt(
        TelluricAxialTiltDifference::Minimal,
    )) {
        -10
    } else if special_traits.contains(&CelestialBodySpecialTrait::UnusualAxialTilt(
        TelluricAxialTiltDifference::Extreme,
    )) {
        18
    } else {
        0
    };
    let roll = rng.roll(3, 6, modifier);

    let mut axial_tilt: f32;
    if roll <= 6 {
        axial_tilt = rng.roll(2, 6, -2) as f32;
    } else if roll <= 9 {
        axial_tilt = 10.0 + rng.roll(2, 6, -2) as f32;
    } else if roll <= 12 {
        axial_tilt = 20.0 + rng.roll(2, 6, -2) as f32;
    } else if roll <= 14 {
        axial_tilt = 30.0 + rng.roll(2, 6, -2) as f32;
    } else if roll <= 16 {
        axial_tilt = 40.0 + rng.roll(2, 6, -2) as f32;
    } else {
        axial_tilt = {
            let second_roll = rng.roll(1, 6, 0);
            if second_roll <= 2 {
                50.0 + rng.roll(2, 6, -2) as f32
            } else if second_roll <= 4 {
                60.0 + rng.roll(2, 6, -2) as f32
            } else if second_roll <= 5 {
                70.0 + rng.roll(2, 6, -2) as f32
            } else {
                80.0 + rng.roll(2, 6, -2) as f32
            }
        };
    }
    axial_tilt += rng.roll(1, 101, -51) as f32 / 100.0;
    if axial_tilt < 0.0 {
        axial_tilt = 0.0;
    }

    axial_tilt
}

/// Generates the eccentricity, and the smallest and largest distance that follow from it.
fn generate_eccentricity(body: &OrbitingBody) -> (f64, f64, f64) {
    let mut rng = body.dice("ect");
    let orbit_distance = body.distance;
    let gas_giant_arrangement = body.ctx.gas_giant_arrangement;
    let eccentricity_modifier =
        if !body.is_moon() && gas_giant_arrangement == GasGiantArrangement::ConventionalGasGiant {
            -6
        } else if body.is_gas_giant
            && gas_giant_arrangement == GasGiantArrangement::EccentricGasGiant
            && body.blackbody_temperature < 170
        {
            -4
        } else if body.is_moon() && body.size != CelestialBodySize::Puny {
            -2
        } else {
            0
        };
    let roll = rng.roll(3, 6, eccentricity_modifier);
    let eccentricity = ((if roll <= 3 {
        0.0
    } else if roll <= 6 {
        0.05
    } else if roll <= 9 {
        0.1
    } else if roll <= 11 {
        0.15
    } else if roll <= 12 {
        0.2
    } else if roll <= 13 {
        0.3
    } else if roll <= 14 {
        0.4
    } else if roll <= 15 {
        0.5
    } else if roll <= 16 {
        0.6
    } else if roll <= 17 {
        0.7
    } else {
        0.8
    }) + (rng.roll(1, 11, -6) as f64 * 0.01))
        .max(0.0)
        .min(0.8);
    let min_separation = if eccentricity < 0.001 {
        orbit_distance
    } else {
        (1.0 - eccentricity) * orbit_distance
    };
    let max_separation = if eccentricity < 0.001 {
        orbit_distance
    } else {
        (1.0 + eccentricity) * orbit_distance
    };
    (eccentricity, min_separation, max_separation)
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
