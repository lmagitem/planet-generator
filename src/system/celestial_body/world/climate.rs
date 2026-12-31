//! The temperature and the climate of a world.

use crate::life::types::LifeLevel;
use crate::system::celestial_body::traits::types::TideLockTarget;
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::types::CelestialBodySize;
use crate::system::celestial_body::world::basics::WorldBasics;
use crate::system::celestial_body::world::types::CelestialBodyWorldType;
use crate::system::celestial_body::world::types::WorldClimateType;
use crate::system::contents::utils::SPACE_TEMPERATURE;

/// The temperature of the surface in kelvins. Bright ground reflects a part of the light, and thick
/// air keeps the heat.
pub(super) fn adjust_blackbody_temperature(
    basics: &WorldBasics,
    blackbody_temperature: u32,
    world_type: CelestialBodyWorldType,
    hydrosphere: f32,
    atmospheric_pressure: f32,
) -> u32 {
    let &WorldBasics {
        ctx,
        size,
        tidal_heating,
        ..
    } = basics;
    let star_age = ctx.star_age;
    let mut rng = basics.dice("temp");

    if world_type == CelestialBodyWorldType::ProtoWorld {
        return 950 + (rng.roll(2, 600, 0) as f32 / star_age.max(1.0)) as u32 + tidal_heating * 10;
    }

    let absorption_factor = match world_type {
        CelestialBodyWorldType::Ice | CelestialBodyWorldType::DirtySnowball => {
            if size == CelestialBodySize::Standard || size == CelestialBodySize::Large {
                0.86
            } else if size == CelestialBodySize::Small {
                0.93
            } else {
                0.86
            }
        }
        CelestialBodyWorldType::Ammonia => 0.84,
        CelestialBodyWorldType::GeoActive => 0.77,
        CelestialBodyWorldType::Hadean => 0.67,
        CelestialBodyWorldType::Rock => {
            if size == CelestialBodySize::Standard || size == CelestialBodySize::Large {
                0.95
            } else if size == CelestialBodySize::Small {
                0.96
            } else {
                0.97
            }
        }
        CelestialBodyWorldType::Ocean | CelestialBodyWorldType::Terrestrial => {
            if hydrosphere <= 20.0 {
                0.95
            } else if hydrosphere <= 50.0 {
                0.92
            } else if hydrosphere <= 90.0 {
                0.88
            } else {
                0.84
            }
        }
        CelestialBodyWorldType::Greenhouse => 0.77,
        CelestialBodyWorldType::Chthonian => 0.97,
        _ => 0.97,
    };
    let greenhouse_factor = if atmospheric_pressure <= 1.0 {
        0.16 * atmospheric_pressure
    } else if atmospheric_pressure < 92.0 {
        0.16 + atmospheric_pressure * 0.0202
    } else {
        0.16 + 92.0 * 0.0202 + (0.001 * (atmospheric_pressure - 92.0))
    };
    let adjusted = blackbody_temperature as f32 * (absorption_factor * (1.0 + greenhouse_factor));
    (adjusted as u32).max(SPACE_TEMPERATURE)
}

/// Whether the world always shows the same side to the body that it orbits.
pub(super) fn check_if_ribbon_world(special_traits: &[CelestialBodySpecialTrait]) -> bool {
    let mut is_ribbon_world = false;
    for special_trait in special_traits {
        if let CelestialBodySpecialTrait::TideLocked(target) = special_trait {
            if *target == TideLockTarget::Orbited {
                is_ribbon_world = true;
            }
        }
    }
    is_ribbon_world
}

/// The climate of a terrestrial or ocean world. All the others are dead.
pub(super) fn generate_climate(
    blackbody_temperature: u32,
    world_type: CelestialBodyWorldType,
    is_ribbon_world: bool,
    hydrosphere: f32,
    cryosphere: f32,
    humidity: f32,
    is_moon: bool,
    life_level: LifeLevel,
) -> WorldClimateType {
    let mut climate = None;

    if world_type != CelestialBodyWorldType::Terrestrial
        && world_type != CelestialBodyWorldType::Ocean
    {
        climate = Some(WorldClimateType::Dead)
    }

    if climate.is_none() {
        if is_ribbon_world && !is_moon {
            climate = Some(WorldClimateType::Ribbon);
        }
    }

    if climate.is_none() {
        let humidity_rating = if humidity < 35.0 {
            0 // Low
        } else if humidity < 75.0 {
            2 // Moderate
        } else {
            3 // High
        };
        let hydrosphere_rating = if hydrosphere < 35.0 {
            0 // Low
        } else if hydrosphere < 50.0 {
            1 // Moderate-
        } else if hydrosphere < 75.0 {
            2 // Moderate+
        } else if hydrosphere < 90.0 {
            3 // High
        } else {
            4 // Ocean
        };
        let cryosphere_rating = if cryosphere < 10.0 {
            0 // Low
        } else if cryosphere < 30.0 {
            2 // Moderate
        } else {
            3 // High
        };

        if climate.is_none() && humidity_rating <= 0 {
            // Low humidity
            if hydrosphere_rating <= 0 && cryosphere_rating <= 1 {
                climate = Some(WorldClimateType::Desert);
            }
        }
        if climate.is_none()
            && humidity >= 65.0
            && cryosphere_rating <= 0
            && life_level.as_u8() >= LifeLevel::PlantLike.as_u8()
        {
            // Fairly high humidity, enough for forests between seas
            if hydrosphere_rating == 1 {
                climate = Some(WorldClimateType::Jungle);
            } else if hydrosphere_rating == 2 {
                climate = Some(WorldClimateType::Tropical);
            }
        }
        if climate.is_none() && humidity_rating <= 2 {
            // Moderate humidity
            if climate.is_none() && hydrosphere_rating <= 0 && cryosphere_rating <= 2 {
                if blackbody_temperature < 291 && life_level.as_u8() >= LifeLevel::PlantLike.as_u8()
                {
                    climate = Some(WorldClimateType::Steppe);
                } else if life_level.as_u8() >= LifeLevel::PlantLike.as_u8() {
                    climate = Some(WorldClimateType::Savanna);
                }
            }
            if climate.is_none() && hydrosphere_rating <= 2 {
                if cryosphere_rating <= 2 {
                    climate = Some(WorldClimateType::Terrestrial);
                } else if blackbody_temperature <= 278
                    && life_level.as_u8() >= LifeLevel::PlantLike.as_u8()
                {
                    climate = Some(WorldClimateType::Taiga);
                }
            }
        }
        if climate.is_none() && humidity_rating <= 10 {
            // High humidity
            if climate.is_none() && hydrosphere_rating <= 0 {
                if blackbody_temperature <= 267 {
                    climate = Some(WorldClimateType::Tundra);
                } else {
                    climate = Some(WorldClimateType::MudBall);
                }
            }
            if climate.is_none() && hydrosphere_rating <= 3 {
                if cryosphere_rating <= 1 && life_level.as_u8() >= LifeLevel::PlantLike.as_u8() {
                    climate = Some(WorldClimateType::Rainforest);
                }
            }
            if climate.is_none() && blackbody_temperature <= 263 {
                climate = Some(WorldClimateType::Arctic);
            }
            if climate.is_none() && hydrosphere_rating >= 4 {
                climate = Some(WorldClimateType::Ocean);
            }
            if climate.is_none() && hydrosphere_rating <= 1 {
                climate = Some(WorldClimateType::MudBall);
            }
        }
    }

    climate.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jungles_and_tropical_worlds_need_a_fairly_high_humidity() {
        let climate = |humidity, hydrosphere, cryosphere, life_level| {
            generate_climate(
                300,
                CelestialBodyWorldType::Terrestrial,
                false,
                hydrosphere,
                cryosphere,
                humidity,
                false,
                life_level,
            )
        };
        let plants = LifeLevel::PlantLike;

        assert_eq!(
            climate(64.0, 40.0, 0.0, plants),
            WorldClimateType::Terrestrial
        );
        assert_eq!(climate(65.0, 40.0, 0.0, plants), WorldClimateType::Jungle);
        assert_eq!(climate(65.0, 60.0, 0.0, plants), WorldClimateType::Tropical);
        assert_eq!(climate(90.0, 60.0, 0.0, plants), WorldClimateType::Tropical);
        assert_eq!(
            climate(90.0, 80.0, 0.0, plants),
            WorldClimateType::Rainforest
        );
        // Ice or a lack of plants leave a temperate world.
        assert_eq!(
            climate(70.0, 60.0, 20.0, plants),
            WorldClimateType::Terrestrial
        );
        assert_eq!(
            climate(70.0, 60.0, 0.0, LifeLevel::UniCellular),
            WorldClimateType::Terrestrial
        );
    }
}
