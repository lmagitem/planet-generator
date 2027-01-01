use crate::generator::types::GenerationSettings;
use crate::system::celestial_body::gaseous::constants::MASS_TO_DENSITY_DATASET;
use crate::system::celestial_body::gaseous::GaseousBodyDetails;
use crate::system::celestial_body::giant::{complete_giant, Giant};
use crate::system::celestial_body::place::BodyPlace;
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::types::CelestialBodyComposition;
use crate::system::celestial_body::types::CelestialBodyDetails;
use crate::system::celestial_body::types::CelestialBodySize;
use crate::system::celestial_body::CelestialBody;
use crate::system::celestial_disk::belt::types::CelestialBeltType;
use crate::system::orbital_point::types::AstronomicalObject;
use crate::system::orbital_point::types::Orbit;
use crate::system::orbital_point::OrbitalPoint;
use crate::system::star::types::StarGenContext;
use crate::system::star::types::StarSpectralType;
use crate::utils::math::MathUtils;
use seeded_dice_roller::SeededDiceRoller;
use std::fmt::Write as _;
use std::mem::discriminant;

impl GaseousBodyDetails {
    /// Returns the generated gas giant and its list of moons.
    pub(crate) fn generate_gas_giant(
        ctx: &StarGenContext,
        settings: &GenerationSettings,
        body_id: u32,
        orbit: Orbit,
        orbit_distance: f64,
        populated_orbit_index: u32,
        next_id: &mut u32,
    ) -> (OrbitalPoint, Vec<OrbitalPoint>) {
        let mut rng = ctx.system.with_step(&settings.seed, |step| {
            let _ = write!(
                step,
                "sys_{}_{}_str_{}_gas_bdy{}",
                ctx.system.coord, ctx.system.system_index, ctx.star_id, body_id
            );
        });
        let mut special_traits: Vec<CelestialBodySpecialTrait>;
        let is_proto_giant = if let Some(traits) = &settings
            .celestial_body
            .gaseous_body_settings
            .fixed_special_traits
        {
            special_traits = traits.clone();
            traits
                .iter()
                .find(|o| discriminant(*o) == discriminant(&CelestialBodySpecialTrait::ProtoGiant))
                .is_some()
        } else {
            special_traits = Vec::new();
            false
        };
        let size_modifier = Self::get_gas_body_size_modifier(
            ctx.star_mass,
            &ctx.star_type,
            &mut rng,
            is_proto_giant,
        );
        let roll_result = rng.roll(1, 400, size_modifier);

        let mass;
        let size;
        let place = BodyPlace::new(
            ctx,
            body_id,
            populated_orbit_index,
            Some(orbit),
            orbit_distance,
            Vec::new(),
        );
        if !is_proto_giant && roll_result <= 2 {
            // TODO: Gas cloud
            let cloud = AstronomicalObject::GaseousBody(CelestialBody::new(
                None, // No need to fill it inside the object, a call to update_existing_orbits will be made at the end of the generation
                body_id,
                place.name(),
                0.0,
                0.0,
                0.0,
                0.0,
                place.blackbody_temperature,
                0,
                CelestialBodySize::Large,
                CelestialBodyDetails::Cloud(CelestialBodyComposition::Gaseous),
            ));
            let point = OrbitalPoint::new(body_id, place.own_orbit, cloud, Vec::new());
            return (point, Vec::new());
        } else if !is_proto_giant && roll_result <= 6 {
            // TODO: Gas belt
            return (place.into_belt(CelestialBeltType::GasBelt), Vec::new());
        } else if roll_result <= 106 {
            // Gas planet (2 to 16 masses)
            mass = rng.roll(1, 1600 - (200 - 1), 200 - 1) as f64 / 100.0;
            size = CelestialBodySize::Large;
        } else if roll_result <= 326 {
            // Gas giant (16.001 to 162)
            mass = rng.roll(1, 16200 - (1600 - 1), 1600 - 1) as f64 / 100.0;
            size = CelestialBodySize::Giant;
        } else if roll_result <= 386 {
            // Gas supergiant (162.001 to 2000)
            mass = rng.roll(1, 200000 - (16200 - 1), 16200 - 1) as f64 / 100.0;
            size = CelestialBodySize::Supergiant;
        } else if roll_result > 396 && roll_result <= 400 {
            // TODO: Brown dwarf
            mass = rng.roll(1, 800000 - (413140 - 1), 413140 - 1) as f64 / 100.0;
            size = CelestialBodySize::Hypergiant;
        } else {
            // Gas hypergiant (2000.001 to 4131)
            mass = rng.roll(1, 413100 - (200000 - 1), 200000 - 1) as f64 / 100.0;
            size = CelestialBodySize::Hypergiant;
        }

        let density = MathUtils::round_f32_to_precision(
            (interpolate_density(mass) + (rng.roll(1, 61, -31) as f64 / 100.0)) as f32,
            4,
        );
        // TODO: Atmospheric composition
        let Giant { body, orbit, moons } = complete_giant(
            &place,
            size,
            mass,
            density,
            next_id,
            |mut turning_traits| {
                // The list of a gas giant without any peculiarity stays empty.
                turning_traits.retain(|t| *t != CelestialBodySpecialTrait::NoPeculiarity);
                special_traits.append(&mut turning_traits);
                CelestialBodyDetails::Gaseous(GaseousBodyDetails::new(special_traits))
            },
        );
        let planet = AstronomicalObject::GaseousBody(body);
        let moon_orbits = moons.iter().filter_map(|o| o.own_orbit.clone()).collect();
        (
            OrbitalPoint::new(body_id, Some(orbit), planet, moon_orbits),
            moons,
        )
    }

    fn get_gas_body_size_modifier(
        star_mass: f64,
        star_type: &StarSpectralType,
        rng: &mut SeededDiceRoller,
        is_proto_giant: bool,
    ) -> i32 {
        let mut size_modifier = 0;
        size_modifier += match star_type {
            StarSpectralType::WR(_)
            | StarSpectralType::O(_)
            | StarSpectralType::B(_)
            | StarSpectralType::A(_) => {
                if rng.roll(1, 50, 0) == 1 {
                    0
                } else {
                    -(star_mass * 10.0) as i32
                }
            }
            StarSpectralType::F(_) => 20,
            StarSpectralType::K(_) => -20,
            StarSpectralType::M(_) => -40,
            StarSpectralType::L(_) | StarSpectralType::T(_) | StarSpectralType::Y(_) => -100,
            _ => 0,
        };
        size_modifier += if is_proto_giant { 100 } else { 0 };
        size_modifier
    }
}

pub fn interpolate_density(mass: f64) -> f64 {
    let mut prev_point = MASS_TO_DENSITY_DATASET[0];
    for &point in MASS_TO_DENSITY_DATASET.iter().skip(1) {
        if mass <= prev_point.0 && mass >= point.0 {
            if prev_point.0 == point.0 {
                return point.1;
            }
            let fraction = (mass - point.0) / (prev_point.0 - point.0);
            return point.1 + fraction * (prev_point.1 - point.1);
        }
        prev_point = point;
    }
    // The dataset spans (f64::MAX, _) down to (0.0, _): only a negative (or NaN)
    // mass falls through, which used to panic. Clamp to the dataset's edge instead.
    if mass > MASS_TO_DENSITY_DATASET[0].0 {
        MASS_TO_DENSITY_DATASET[0].1
    } else {
        MASS_TO_DENSITY_DATASET[MASS_TO_DENSITY_DATASET.len() - 1].1
    }
}
