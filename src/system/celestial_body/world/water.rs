//! The liquids and the ice of a world, most often water, and how humid they make its air.

use crate::system::celestial_body::traits::types::TelluricVolatileDensityDifference;
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::types::CelestialBodySize;
use crate::system::celestial_body::world::basics::WorldBasics;
use crate::system::celestial_body::world::types::CelestialBodyCoreHeat;
use crate::system::celestial_body::world::types::CelestialBodyWorldType;
use crate::system::celestial_body::world::types::MagneticFieldStrength;
use crate::system::celestial_body::world::types::WorldTemperatureCategory;
use crate::system::contents::elements::liquid_majority_composition_likelihood;
use crate::system::contents::elements::ChemicalComponent;
use crate::system::contents::elements::ElementPresenceOccurrence;
use crate::system::star::types::StarPeculiarity;
use std::cmp::Ordering;

/// How much of the surface is covered by liquids, in percent. `compute_oceans` decides later which
/// liquid it is.
pub(super) fn generate_hydrosphere(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    special_traits: &[CelestialBodySpecialTrait],
    magnetic_field: MagneticFieldStrength,
) -> f32 {
    let &WorldBasics {
        size,
        density,
        tidal_heating,
        ..
    } = basics;
    let mut rng = basics.dice("hydr");

    let mut hydrosphere = {
        let mut modifier = match magnetic_field {
            MagneticFieldStrength::None => -3000,
            MagneticFieldStrength::Weak => -1500,
            MagneticFieldStrength::Moderate => 0,
            MagneticFieldStrength::Strong => 1000,
            MagneticFieldStrength::VeryStrong => 2000,
            MagneticFieldStrength::Extreme => 3000,
        };
        modifier += if special_traits.contains(&CelestialBodySpecialTrait::UnusualVolatileDensity(
            TelluricVolatileDensityDifference::Poor,
        )) {
            -2000
        } else if special_traits.contains(&CelestialBodySpecialTrait::UnusualVolatileDensity(
            TelluricVolatileDensityDifference::Rich,
        )) {
            2000
        } else {
            0
        };
        modifier += if tidal_heating < 1 {
            -1000
        } else if tidal_heating < 3 {
            0
        } else if tidal_heating < 5 {
            1000
        } else {
            2000
        };
        match world_type {
            CelestialBodyWorldType::Ice => {
                if size == CelestialBodySize::Small {
                    (rng.roll(1, 6000, 2499 + modifier) as f32 / 100.0)
                        .min(85.0)
                        .max(0.0)
                } else if size == CelestialBodySize::Standard || size == CelestialBodySize::Large {
                    (rng.roll(2, 6000, -10000 + modifier) as f32 / 100.0)
                        .min(20.0)
                        .max(0.0)
                } else {
                    0.0
                }
            }
            CelestialBodyWorldType::Greenhouse => {
                if size == CelestialBodySize::Standard || size == CelestialBodySize::Large {
                    (rng.roll(2, 6000, -7000 + modifier) as f32 / 100.0)
                        .min(50.0)
                        .max(0.0)
                } else {
                    0.0
                }
            }
            CelestialBodyWorldType::Ammonia => {
                if size == CelestialBodySize::Standard || size == CelestialBodySize::Large {
                    (rng.roll(2, 5001, 1998 + modifier) as f32 / 100.0)
                        .min(100.0)
                        .max(20.0)
                } else {
                    0.0
                }
            }
            CelestialBodyWorldType::Ocean => (rng.roll(1, 2250, 8249 + modifier) as f32 / 100.0)
                .min(100.0)
                .max(if density < 1.5 {
                    97.5
                } else if density < 1.9 {
                    95.0
                } else if density < 2.5 {
                    90.0
                } else {
                    87.5
                }),
            CelestialBodyWorldType::Terrestrial => (rng.roll(1, 9001, 99 + modifier) as f32
                / 100.0)
                .min(if density < 1.9 {
                    100.0
                } else if density < 2.5 {
                    95.0
                } else {
                    90.0
                })
                .max(if density < 1.5 {
                    95.0
                } else if density < 1.9 {
                    70.0
                } else if density < 2.5 {
                    50.5
                } else {
                    9.8
                }),
            _ => 0.0,
        }
    };

    if hydrosphere > 0.01 {
        hydrosphere += rng.roll(1, 101, -51) as f32 / 100.0;
    }

    hydrosphere.min(100.0).max(0.0)
}

pub(super) fn set_as_ocean_if_too_much_water(
    world_type: CelestialBodyWorldType,
    hydrosphere: f32,
) -> CelestialBodyWorldType {
    if hydrosphere >= 90.0 && world_type == CelestialBodyWorldType::Terrestrial {
        CelestialBodyWorldType::Ocean
    } else {
        world_type
    }
}

pub(super) fn set_ocean_as_terrestrial_if_too_little_water(
    world_type: CelestialBodyWorldType,
    hydrosphere: f32,
) -> CelestialBodyWorldType {
    if hydrosphere < 87.5 && world_type == CelestialBodyWorldType::Ocean {
        CelestialBodyWorldType::Terrestrial
    } else {
        world_type
    }
}

/// Adds oceans or lakes to the peculiarities of the world. Terrestrial and ocean worlds always have
/// water, the others a liquid that suits their temperature. Returns the covered surface in percent and
/// the air pressure, which can change so that the liquid can exist. Without a suitable liquid, the
/// surface is dry.
pub(super) fn compute_oceans(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    blackbody_temperature: u32,
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
    mut hydrosphere: f32,
    mut atmospheric_pressure: f32,
) -> (f32, f32) {
    let star_traits = &basics.ctx.star_traits;
    if hydrosphere > 0.001 {
        let mut chosen_component = None;

        if world_type == CelestialBodyWorldType::Terrestrial
            || world_type == CelestialBodyWorldType::Ocean
        {
            chosen_component = Some(ChemicalComponent::Water);
        } else if let Some(components) =
            ChemicalComponent::components_liquid_at(blackbody_temperature, atmospheric_pressure)
        {
            if !components.is_empty() {
                // Pick the most likely component to be the majority of liquid
                let mut candidates: Vec<(ChemicalComponent, f64)> = vec![];
                for &component in &components {
                    let score = liquid_majority_composition_likelihood(component, star_traits);
                    if score > 0.0 {
                        candidates.push((component, score));
                    }
                }
                candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));
                chosen_component = candidates.first().map(|s| s.0);

                if let Some(chosen) = chosen_component {
                    // If only one component was available, and not at the current pressure, modify the current pressure.
                    if !chosen.can_exist_as_liquid(blackbody_temperature, atmospheric_pressure) {
                        if let Some((_, triple_point_pressure)) = chosen.triple_point() {
                            if triple_point_pressure <= 1.0 {
                                let mut rng = basics.dice("ocean");
                                atmospheric_pressure = triple_point_pressure as f32
                                    + rng.roll(1, 200, -1) as f32 / 100.0;
                            } else {
                                chosen_component = None;
                            }
                        }
                    }
                }
            }
        }

        // Then add lakes or oceans to the body
        if let Some(chosen) = chosen_component {
            if hydrosphere > 0.001 && hydrosphere < 50.0 {
                special_traits.push(CelestialBodySpecialTrait::Lakes(chosen));
            } else if hydrosphere >= 50.0 {
                special_traits.push(CelestialBodySpecialTrait::Oceans(chosen));
            }
        }

        if chosen_component.is_none() {
            // Nothing can be liquid so remove the hydrosphere
            hydrosphere = 0.0;
        }
    }
    (hydrosphere, atmospheric_pressure)
}

/// Adds an ocean under the surface to the peculiarities of some icy worlds, if a hot core or strong
/// tides melt their ice from below.
pub(super) fn compute_subsurface_oceans(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    core_heat: CelestialBodyCoreHeat,
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
) {
    let &WorldBasics {
        ctx,
        density,
        tidal_heating,
        ..
    } = basics;
    let mut rng = basics.dice("sbocean");

    let mut can_have_water = true;
    let mut random_chance = 1;
    let mut random_chance_for_other_types = 6;
    for peculiarity in &ctx.star_traits {
        if let StarPeculiarity::UnusualElementPresence((peculiar_component, occurrence)) =
            peculiarity
        {
            if *peculiar_component == ChemicalComponent::Water {
                match occurrence {
                    ElementPresenceOccurrence::Absence => {
                        can_have_water = false;
                    }
                    ElementPresenceOccurrence::VeryLow => {
                        random_chance = 3;
                        random_chance_for_other_types = 24;
                    }
                    ElementPresenceOccurrence::Low => {
                        random_chance = 2;
                        random_chance_for_other_types = 12
                    }
                    ElementPresenceOccurrence::Normal => {}
                    ElementPresenceOccurrence::High => {
                        random_chance_for_other_types = 3;
                    }
                    ElementPresenceOccurrence::VeryHigh => {
                        random_chance_for_other_types = 2;
                    }
                    ElementPresenceOccurrence::Omnipresence => {
                        random_chance_for_other_types = 1;
                    }
                }
            }
        }
    }
    if (can_have_water
        && (core_heat == CelestialBodyCoreHeat::ActiveCore
            || core_heat == CelestialBodyCoreHeat::IntenseCore
            || tidal_heating >= 5))
        && ((world_type == CelestialBodyWorldType::Ice && rng.roll(1, random_chance, 0) == 1)
            || ((world_type == CelestialBodyWorldType::Ammonia
                || world_type == CelestialBodyWorldType::Hadean
                || world_type == CelestialBodyWorldType::DirtySnowball)
                && density < 5.0
                && rng.roll(1, random_chance_for_other_types, 0) == 1))
    {
        special_traits.push(CelestialBodySpecialTrait::SubSurfaceOceans(
            ChemicalComponent::Water,
        ));
    }
}

/// Whether there is water on the surface, water under it, and any other liquid.
pub(super) fn check_for_volatiles_presence(
    special_traits: &[CelestialBodySpecialTrait],
) -> (bool, bool, bool) {
    let mut is_there_surface_water = false;
    let mut is_there_underground_water = false;
    let mut is_there_something_else_than_water = false;
    for special_trait in special_traits {
        if let CelestialBodySpecialTrait::Oceans(peculiar_component)
        | CelestialBodySpecialTrait::Lakes(peculiar_component)
        | CelestialBodySpecialTrait::SubSurfaceOceans(peculiar_component) = special_trait
        {
            if peculiar_component == &ChemicalComponent::Water {
                if special_trait
                    == &CelestialBodySpecialTrait::SubSurfaceOceans(*peculiar_component)
                {
                    is_there_underground_water = true;
                } else {
                    is_there_surface_water = true;
                }
            } else {
                is_there_something_else_than_water = true;
            }
        }
    }
    (
        is_there_surface_water,
        is_there_underground_water,
        is_there_something_else_than_water,
    )
}

/// The surface covered by liquids, by ice over water and by ice over land, in percent. Ice takes its
/// share from oceans and land alike, but next to other liquids than water it only lies on land.
pub(super) fn generate_cryosphere_and_adjust_hydrosphere(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    is_ribbon_world: bool,
    was_there_something_else_than_water: bool,
    hydrosphere: f32,
    temperature_category: WorldTemperatureCategory,
) -> (f32, f32, f32) {
    let mut cryosphere;
    let mut ice_over_water = 0.0;
    let ice_over_land;
    let mut hydrosphere = hydrosphere;
    let mut rng = basics.dice("cryo");

    let to_roll = match world_type {
        CelestialBodyWorldType::Greenhouse
        | CelestialBodyWorldType::Chthonian
        | CelestialBodyWorldType::VolatilesGiant
        | CelestialBodyWorldType::ProtoWorld => (0, 0, 0, 0),
        CelestialBodyWorldType::Ice | CelestialBodyWorldType::Hadean => (10000, 7000, 6500, 10000),
        CelestialBodyWorldType::DirtySnowball => (10000, 3000, 2000, 10000),
        CelestialBodyWorldType::GeoActive => match temperature_category {
            WorldTemperatureCategory::Frozen
            | WorldTemperatureCategory::VeryCold
            | WorldTemperatureCategory::Cold
            | WorldTemperatureCategory::Chilly => (20000, -10000, 0, 10000),
            _ => (0, 0, 0, 0),
        },
        CelestialBodyWorldType::Ammonia => match temperature_category {
            WorldTemperatureCategory::Frozen
            | WorldTemperatureCategory::VeryCold
            | WorldTemperatureCategory::Cold
            | WorldTemperatureCategory::Chilly
            | WorldTemperatureCategory::Cool
            | WorldTemperatureCategory::Temperate
            | WorldTemperatureCategory::Warm => (10000, 1000, 0, 10000),
            _ => (0, 0, 0, 0),
        },
        CelestialBodyWorldType::Rock => match temperature_category {
            WorldTemperatureCategory::Frozen
            | WorldTemperatureCategory::VeryCold
            | WorldTemperatureCategory::Cold
            | WorldTemperatureCategory::Chilly => (10000, -5000, 0, 6000),
            _ => (0, 0, 0, 0),
        },
        CelestialBodyWorldType::Ocean | CelestialBodyWorldType::Terrestrial => {
            match temperature_category {
                WorldTemperatureCategory::Frozen => (7000, 7000, 6000, 10000),
                WorldTemperatureCategory::VeryCold => (7500, 3500, 3000, 10000),
                WorldTemperatureCategory::Cold => (5000, 2500, 2000, 9000),
                WorldTemperatureCategory::Chilly => (4000, 1500, 1000, 7000),
                WorldTemperatureCategory::Cool => (3000, 1000, 500, 5000),
                WorldTemperatureCategory::Temperate => (2500, 450, 300, 3000),
                WorldTemperatureCategory::Warm => (1500, 350, 0, 2000),
                WorldTemperatureCategory::Hot => (500, 250, 0, 1000),
                WorldTemperatureCategory::VeryHot => (0, 0, 0, 0),
                WorldTemperatureCategory::Scorching => (0, 0, 0, 0),
                WorldTemperatureCategory::Infernal => (0, 0, 0, 0),
            }
        }
    };
    cryosphere = if to_roll.0 == 0 {
        0.0
    } else {
        rng.roll(1, to_roll.0, to_roll.1)
            .max(to_roll.2)
            .min(to_roll.3) as f32
            / 100.0
    };

    cryosphere -= cryosphere / 2.0;
    cryosphere += cryosphere * (hydrosphere / 75.0);

    if is_ribbon_world && cryosphere <= 30.0 && cryosphere > 0.001 {
        cryosphere += rng.roll(1, 2000, 0) as f32 / 100.0;
    } else if is_ribbon_world && cryosphere >= 50.0 {
        cryosphere -= rng.roll(1, 2000, 0) as f32 / 100.0;
    }

    // Add some digits if round number
    if cryosphere > 0.01 {
        cryosphere += rng.roll(1, 101, -51) as f32 / 100.0;
    }
    cryosphere = cryosphere.min(100.0).max(0.0);

    if was_there_something_else_than_water {
        ice_over_land = cryosphere;
    } else {
        // Remove proportionally from land and oceans to make room for ices
        let land_prop = (100.0 - hydrosphere) / 100.0;
        let water_prop = hydrosphere / 100.0;
        ice_over_land = cryosphere * land_prop;
        ice_over_water = cryosphere * water_prop;
        hydrosphere = hydrosphere - ice_over_water;
    }

    (hydrosphere, ice_over_water, ice_over_land)
}

/// The average humidity in percent, or -1 for a world that is too cold or has too little air.
pub(super) fn generate_relative_humidity(
    basics: &WorldBasics,
    blackbody_temperature: u32,
    is_there_water: bool,
    is_there_something_else_than_water: bool,
    hydrosphere: f32,
    atmospheric_pressure: f32,
    cryosphere: f32,
    land_area_percentage: f32,
) -> f32 {
    if blackbody_temperature > 223 && atmospheric_pressure > 0.01 {
        let mut rng = basics.dice("hmdt");

        let ocean_humidity = {
            if blackbody_temperature <= 223 {
                80.0
            } else if blackbody_temperature <= 243 {
                75.0
            } else if blackbody_temperature <= 273 {
                80.0
            } else if blackbody_temperature <= 303 {
                75.0
            } else if blackbody_temperature <= 313 {
                70.0
            } else if blackbody_temperature <= 323 {
                65.0
            } else if blackbody_temperature <= 333 {
                60.0
            } else if blackbody_temperature <= 343 {
                55.0
            } else if blackbody_temperature <= 363 {
                45.0
            } else {
                35.0
            }
        };
        let ice_humidity = {
            if blackbody_temperature <= 163 {
                100.0
            } else if blackbody_temperature <= 173 {
                95.0
            } else if blackbody_temperature <= 183 {
                90.0
            } else if blackbody_temperature <= 193 {
                85.0
            } else if blackbody_temperature <= 203 {
                80.0
            } else if blackbody_temperature <= 213 {
                85.0
            } else if blackbody_temperature <= 223 {
                82.5
            } else if blackbody_temperature <= 253 {
                80.0
            } else if blackbody_temperature <= 263 {
                77.5
            } else if blackbody_temperature <= 273 {
                72.5
            } else if blackbody_temperature <= 283 {
                67.5
            } else if blackbody_temperature <= 293 {
                62.5
            } else if blackbody_temperature <= 303 {
                57.5
            } else if blackbody_temperature <= 313 {
                52.5
            } else if blackbody_temperature <= 323 {
                47.5
            } else if blackbody_temperature <= 333 {
                42.5
            } else if blackbody_temperature <= 343 {
                37.5
            } else {
                32.5
            }
        };

        let land_humidity = if hydrosphere >= 0.01 && is_there_water {
            (((rng.roll(1, 1000, 0) as f32 / 10.0) + hydrosphere) / 2.0)
                .min(100.0)
                .max(0.0)
        } else {
            (rng.roll(1, 15000, -10000) as f32 / 10000.0)
                .min(10.0)
                .max(0.0)
        };

        if is_there_water || cryosphere <= 0.01 {
            // The sum of relative humidity everywhere
            ((hydrosphere / 100.0) * ocean_humidity)
                + ((cryosphere / 100.0) * ice_humidity)
                + (land_area_percentage / 100.0) * land_humidity
        } else if is_there_something_else_than_water || cryosphere <= 0.01 {
            let ocean_water_percentage = (rng.roll(1, 1000, -500) as f32 / 100.0).max(0.0);
            let ice_water_percentage = rng.roll(1, 1000, 0) as f32 / 100.0;

            // The sum of relative humidity everywhere, taking into account that oceans aren't primarily made of water, and ice might not be either
            ((ocean_water_percentage / 100.0) * ocean_humidity)
                + ((ice_water_percentage / 100.0) * ice_humidity)
                + (land_area_percentage / 100.0) * land_humidity
        } else {
            let ice_water_percentage = rng.roll(1, 1000, 0) as f32 / 100.0;

            // The sum of relative humidity everywhere, taking into account that ices aren't primarily made of water
            ((ice_water_percentage / 100.0) * ice_humidity) + (land_area_percentage / 100.0) * 0.0
        }
    } else {
        -1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::celestial_body::world::basics::with_ordinary_world;

    #[test]
    fn tides_only_melt_an_ocean_under_the_ice_if_there_is_water() {
        let has_subsurface_ocean = |star_traits| {
            with_ordinary_world(star_traits, |basics| {
                let kneaded_world = WorldBasics {
                    tidal_heating: 5,
                    density: 3.0,
                    ..*basics
                };
                let mut special_traits = Vec::new();
                compute_subsurface_oceans(
                    &kneaded_world,
                    CelestialBodyWorldType::Ice,
                    CelestialBodyCoreHeat::FrozenCore,
                    &mut special_traits,
                );
                special_traits.contains(&CelestialBodySpecialTrait::SubSurfaceOceans(
                    ChemicalComponent::Water,
                ))
            })
        };
        let no_water = StarPeculiarity::UnusualElementPresence((
            ChemicalComponent::Water,
            ElementPresenceOccurrence::Absence,
        ));

        assert!(has_subsurface_ocean(Vec::new()));
        assert!(!has_subsurface_ocean(vec![no_water]));
    }

    /// Other liquids than water still hold a little water, which evaporates like that of an ocean
    /// and not like ice.
    #[test]
    fn oceans_of_other_liquids_are_as_humid_as_their_share_of_water() {
        with_ordinary_world(Vec::new(), |basics| {
            let (hydrosphere, atmospheric_pressure, cryosphere, land) = (50.0, 1.0, 20.0, 30.0);
            let humidity = generate_relative_humidity(
                basics,
                300,
                false,
                true,
                hydrosphere,
                atmospheric_pressure,
                cryosphere,
                land,
            );

            let mut rng = basics.dice("hmdt");
            let land_humidity = (rng.roll(1, 15000, -10000) as f32 / 10000.0).clamp(0.0, 10.0);
            let water_in_oceans = (rng.roll(1, 1000, -500) as f32 / 100.0).max(0.0);
            let water_in_ice = rng.roll(1, 1000, 0) as f32 / 100.0;
            // At 300 K, the air above an ocean has a humidity of 75 %, above ice of 57.5 %.
            let expected = water_in_oceans / 100.0 * 75.0
                + water_in_ice / 100.0 * 57.5
                + land / 100.0 * land_humidity;

            assert!((humidity - expected).abs() < 1e-4, "{humidity}, {expected}");
        });
    }

    /// The humidity of 200 worlds of 300 K that only differ by their dice.
    fn humidities(is_there_water: bool, hydrosphere: f32, cryosphere: f32, land: f32) -> Vec<f32> {
        with_ordinary_world(Vec::new(), |basics| {
            (0..200)
                .map(|id| {
                    generate_relative_humidity(
                        &WorldBasics { id, ..*basics },
                        300,
                        is_there_water,
                        !is_there_water,
                        hydrosphere,
                        1.0,
                        cryosphere,
                        land,
                    )
                })
                .collect()
        })
    }

    #[test]
    fn land_can_be_dry_or_humid_near_water() {
        // With hardly any water, a world is half as humid as its roll says.
        let humidities = humidities(true, 0.01, 0.0, 99.99);

        assert!(humidities.iter().all(|h| (0.0..=50.1).contains(h)));
        assert!(humidities.iter().any(|h| *h < 5.0));
        assert!(humidities.iter().any(|h| *h > 45.0));
    }

    #[test]
    fn oceans_without_much_water_never_give_a_negative_humidity() {
        let humidities = humidities(false, 50.0, 20.0, 30.0);

        assert!(humidities.iter().all(|h| *h >= 0.0));
    }
}
