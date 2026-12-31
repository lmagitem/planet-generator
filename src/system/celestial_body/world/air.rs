//! The air of a world: its pressure and the gases that it consists of.

use crate::system::celestial_body::telluric::types::TelluricBodyComposition;
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::types::CelestialBodySize;
use crate::system::celestial_body::world::basics::WorldBasics;
use crate::system::celestial_body::world::gas_mixes::generate_gas_mix;
use crate::system::celestial_body::world::types::CelestialBodyWorldType;
use crate::system::celestial_body::world::types::MagneticFieldStrength;
use crate::system::celestial_body::world::volcanic_gases::generate_volcanic_gases;
use crate::system::contents::elements::ChemicalComponent;
use crate::system::contents::elements::ChemicalComponentPresence;
use crate::system::contents::elements::ElementPresenceOccurrence;
use crate::system::star::types::StarLuminosityClass;
use crate::system::star::types::StarMetallicityDifference;
use crate::system::star::types::StarPeculiarity;
use crate::system::star::types::StarSpectralType;
use crate::system::star::types::ZoneType;
use seeded_dice_roller::SeededDiceRoller;
use std::cmp::Ordering;
use std::mem::discriminant;

/// The pressure of the air at the surface, in atmospheres.
pub(super) fn generate_atmospheric_pressure(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    volcanism_and_tectonics: f32,
    hydrosphere: f32,
) -> f32 {
    let &WorldBasics {
        ctx,
        own_orbit,
        size,
        mass,
        body_type,
        is_moon,
        ..
    } = basics;
    let star_age = ctx.star_age;
    let mut atmospheric_mass_modifier = 0;
    atmospheric_mass_modifier += if own_orbit.average_distance <= 0.2 {
        -2
    } else if own_orbit.average_distance <= 2.0 {
        -1
    } else {
        0
    };
    atmospheric_mass_modifier += if mass >= 20.0 {
        5
    } else if mass >= 10.0 {
        4
    } else if mass >= 6.0 {
        3
    } else if mass >= 3.0 {
        2
    } else if mass >= 1.0 {
        1
    } else if mass < 0.1 {
        -1
    } else {
        0
    };
    atmospheric_mass_modifier += if star_age <= 0.1 {
        1
    } else if star_age >= 10.0 {
        -2
    } else if star_age >= 5.0 {
        -1
    } else {
        0
    };
    atmospheric_mass_modifier += if body_type == TelluricBodyComposition::Icy {
        2
    } else {
        0
    };
    atmospheric_mass_modifier += if size == CelestialBodySize::Tiny {
        -4
    } else if size == CelestialBodySize::Small {
        -2
    } else {
        0
    };
    atmospheric_mass_modifier += if volcanism_and_tectonics < 10.0 {
        -1
    } else if volcanism_and_tectonics < 20.0 {
        0
    } else if volcanism_and_tectonics < 50.0 {
        1
    } else if volcanism_and_tectonics < 100.0 {
        2
    } else {
        5
    };
    atmospheric_mass_modifier += match ctx.star_type {
        StarSpectralType::WR(_) => -5,
        StarSpectralType::O(_) => -4,
        StarSpectralType::B(_) => -3,
        _ => 0,
    };
    atmospheric_mass_modifier += match ctx.star_class {
        StarLuminosityClass::O => -5,
        StarLuminosityClass::Ia => -5,
        StarLuminosityClass::Ib => -5,
        StarLuminosityClass::II => -4,
        StarLuminosityClass::III => -3,
        StarLuminosityClass::XNS => -5,
        _ => 0,
    };
    atmospheric_mass_modifier += if world_type == CelestialBodyWorldType::Chthonian {
        -5
    } else {
        0
    };
    atmospheric_mass_modifier += if is_moon { -2 } else { 0 };
    // The peculiarities of a star add up. However low the modifier gets, the roll below stays inside
    // the table.
    for peculiarity in &ctx.star_traits {
        atmospheric_mass_modifier +=
            if let StarPeculiarity::UnusualMetallicity(metallicity_difference) = peculiarity {
                if discriminant(metallicity_difference)
                    == discriminant(&StarMetallicityDifference::MuchHigher)
                {
                    2
                } else if discriminant(metallicity_difference)
                    == discriminant(&StarMetallicityDifference::Higher)
                {
                    1
                } else if discriminant(metallicity_difference)
                    == discriminant(&StarMetallicityDifference::Lower)
                {
                    -1
                } else {
                    -2
                }
            } else if discriminant(peculiarity)
                == discriminant(&StarPeculiarity::ExcessiveRadiation)
                || discriminant(peculiarity) == discriminant(&StarPeculiarity::PowerfulStellarWinds)
                || discriminant(peculiarity) == discriminant(&StarPeculiarity::StrongMagneticField)
            {
                -2
            } else {
                0
            };
    }
    let mut rng = basics.dice("atmo");
    let mut atmospheric_pressure = if size == CelestialBodySize::Puny {
        0.0
    } else if hydrosphere > 0.1 && world_type != CelestialBodyWorldType::Greenhouse {
        -1.0
    } else {
        match world_type {
            CelestialBodyWorldType::Ice
            | CelestialBodyWorldType::DirtySnowball
            | CelestialBodyWorldType::GeoActive => {
                if size == CelestialBodySize::Tiny && volcanism_and_tectonics < 10.0 {
                    0.0
                } else {
                    -1.0
                }
            }
            CelestialBodyWorldType::Rock => {
                if (size == CelestialBodySize::Tiny || size == CelestialBodySize::Small)
                    && volcanism_and_tectonics < 10.0
                {
                    0.0
                } else {
                    -1.0
                }
            }
            CelestialBodyWorldType::Hadean => {
                if (size == CelestialBodySize::Tiny
                    || size == CelestialBodySize::Small
                    || size == CelestialBodySize::Standard)
                    && volcanism_and_tectonics < 10.0
                {
                    0.0
                } else {
                    -1.0
                }
            }
            CelestialBodyWorldType::Chthonian => {
                if volcanism_and_tectonics < 10.0 {
                    0.0
                } else {
                    -1.0
                }
            }
            CelestialBodyWorldType::Greenhouse => rng.gen_range(1.5..300.0),
            _ => -1.0,
        }
    };
    if atmospheric_pressure < 0.0 {
        let random_pressure_table = [
            (0.0, 0.01),
            (0.0, 0.01),
            (0.01, 0.5),
            (0.01, 0.5),
            (0.01, 0.5),
            (0.5, 0.8),
            (0.5, 0.8),
            (0.8, 1.2),
            (0.8, 1.2),
            (1.2, 1.5),
            (1.2, 1.5),
            (1.2, 1.5),
            (1.5, 10.0),
            (1.5, 10.0),
            (10.0, 300.0),
        ];
        let generic_pressure_table = [
            (0.01, 0.5),
            (0.01, 0.5),
            (0.01, 0.5),
            (0.5, 0.8),
            (0.5, 0.8),
            (0.5, 0.8),
            (0.8, 1.2),
            (0.8, 1.2),
            (0.8, 1.2),
            (0.8, 1.2),
            (1.2, 1.5),
            (1.2, 1.5),
            (1.2, 1.5),
            (1.5, 10.0),
            (1.5, 10.0),
        ];
        let terrestrial_pressure_table = [
            (0.5, 0.8),
            (0.5, 0.8),
            (0.5, 0.8),
            (0.5, 0.8),
            (0.8, 1.2),
            (0.8, 1.2),
            (0.8, 1.2),
            (0.8, 1.2),
            (0.8, 1.2),
            (0.8, 1.2),
            (0.8, 1.2),
            (1.2, 1.5),
            (1.2, 1.5),
            (1.2, 1.5),
            (1.2, 1.5),
        ];
        let atmospheric_pressure_bracket: (f32, f32) = (match world_type {
            CelestialBodyWorldType::GeoActive | CelestialBodyWorldType::Ammonia => {
                generic_pressure_table
            }
            CelestialBodyWorldType::Ocean | CelestialBodyWorldType::Terrestrial => {
                terrestrial_pressure_table
            }
            _ => random_pressure_table,
        })[rng.roll(1, 10, atmospheric_mass_modifier).min(14).max(0) as usize];
        atmospheric_pressure =
            rng.gen_range(atmospheric_pressure_bracket.0..atmospheric_pressure_bracket.1);
    }
    atmospheric_pressure
}

/// Which unusual elements of its star a world has as well, and how much of them.
pub(super) fn generate_unusual_elements(
    basics: &WorldBasics,
    blackbody_temperature: u32,
    atmospheric_pressure: f32,
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
) {
    let mut rng = basics.dice("cmp");
    for star_trait in &basics.ctx.star_traits {
        let StarPeculiarity::UnusualElementPresence((component, occurrence)) = star_trait else {
            continue;
        };
        let roll = rng.roll(
            6,
            10,
            match occurrence {
                ElementPresenceOccurrence::Absence => -40,
                ElementPresenceOccurrence::VeryLow => -30,
                ElementPresenceOccurrence::Low => -15,
                ElementPresenceOccurrence::Normal => 0,
                ElementPresenceOccurrence::High => 15,
                ElementPresenceOccurrence::VeryHigh => 30,
                ElementPresenceOccurrence::Omnipresence => 40,
            },
        );

        let new_occurrence = if roll <= 3 {
            ElementPresenceOccurrence::Absence
        } else if roll <= 13 {
            ElementPresenceOccurrence::VeryLow
        } else if roll <= 23 {
            ElementPresenceOccurrence::Low
        } else if roll <= 43 {
            ElementPresenceOccurrence::Normal
        } else if roll <= 53 {
            ElementPresenceOccurrence::High
        } else if roll <= 63 {
            ElementPresenceOccurrence::VeryHigh
        } else {
            ElementPresenceOccurrence::Omnipresence
        };

        if new_occurrence != ElementPresenceOccurrence::Normal
            && component.is_chemically_stable(blackbody_temperature, atmospheric_pressure)
        {
            special_traits.push(CelestialBodySpecialTrait::UnusualElementPresence((
                *component,
                new_occurrence,
            )));
        }
    }
}

/// The gases of the air with their share in percent, from the largest to the smallest.
pub(super) fn generate_atmospheric_composition(
    basics: &WorldBasics,
    special_traits: &[CelestialBodySpecialTrait],
    magnetic_field: MagneticFieldStrength,
    volcanism: f32,
    hydrosphere: f32,
    blackbody_temperature: u32,
    atmospheric_pressure: f32,
) -> Vec<(f32, ChemicalComponent)> {
    if atmospheric_pressure <= 0.0 {
        return Vec::new();
    }

    let mut air = Air {
        blackbody_temperature,
        atmospheric_pressure,
        magnetic_field: weaken_by_radiation(magnetic_field, basics),
        gases: Vec::new(),
    };
    let mut rng = basics.dice("atcmp");
    if volcanism >= 5.0 {
        for (presence, gas) in generate_volcanic_gases(basics, special_traits, volcanism, &mut rng)
        {
            air.add(presence, gas);
        }
    }
    for (presence, gas) in generate_gas_mix(basics, &mut rng) {
        air.add(presence, gas);
    }

    // The radiation of the star doesn't count for evaporated liquids.
    air.magnetic_field = magnetic_field;
    air.add_evaporated_liquids(special_traits, hydrosphere);
    // TODO: If ice, might add the components into shallow atmospheres from sublimation

    let gases = merge_duplicates(air.gases);
    roll_percentages(gases, &mut basics.dice("atcmp_perct"))
}

/// Adjust planet magnetic field with strength of radiation from the star
fn weaken_by_radiation(
    magnetic_field: MagneticFieldStrength,
    basics: &WorldBasics,
) -> MagneticFieldStrength {
    let mut strength = match magnetic_field {
        MagneticFieldStrength::None => 0,
        MagneticFieldStrength::Weak => 1,
        MagneticFieldStrength::Moderate => 3,
        MagneticFieldStrength::Strong => 6,
        MagneticFieldStrength::VeryStrong => 8,
        MagneticFieldStrength::Extreme => 10,
    };
    strength += match basics.own_orbit.zone {
        ZoneType::Corona => -3,
        ZoneType::InnerLimit => -2,
        ZoneType::InnerZone => -1,
        _ => 0,
    } * match basics.ctx.star_type {
        StarSpectralType::WR(_) | StarSpectralType::O(_) | StarSpectralType::B(_) => 3,
        StarSpectralType::A(_) | StarSpectralType::F(_) => 2,
        _ => 1,
    };

    if strength <= 0 {
        MagneticFieldStrength::None
    } else if strength <= 1 {
        MagneticFieldStrength::Weak
    } else if strength <= 3 {
        MagneticFieldStrength::Moderate
    } else if strength <= 6 {
        MagneticFieldStrength::Strong
    } else if strength <= 8 {
        MagneticFieldStrength::VeryStrong
    } else {
        MagneticFieldStrength::Extreme
    }
}

pub(super) type Gas = (ChemicalComponentPresence, ChemicalComponent);

/// Air to which one gas after the other is added, and what decides whether it can hold them.
struct Air {
    blackbody_temperature: u32,
    atmospheric_pressure: f32,
    magnetic_field: MagneticFieldStrength,
    gases: Vec<Gas>,
}

impl Air {
    fn can_hold(&self, gas: ChemicalComponent) -> bool {
        gas.can_be_retained_as_atmospheric_gas(
            self.blackbody_temperature,
            self.atmospheric_pressure,
            self.magnetic_field,
        )
    }

    fn add(&mut self, presence: ChemicalComponentPresence, gas: ChemicalComponent) {
        let presence = if let Some(index) = self.gases.iter().position(|(_, other)| *other == gas) {
            // If entry already exists, increase its presence
            one_level_more(self.gases.remove(index).0)
        } else if presence == ChemicalComponentPresence::Dominant
            && self.gases.iter().any(|(other, _)| *other == presence)
        {
            // Otherwise if there is already a dominant element, downgrade the presence level
            ChemicalComponentPresence::Significant
        } else {
            presence
        };

        let products = gas.dissociation_products();
        if self.can_hold(gas) {
            // If the element itself can exist as gas, add it
            self.gases.push((presence, gas));
        } else if products.iter().any(|product| self.can_hold(*product)) {
            // Otherwise if its byproducts can exist as gas, add them
            for product in products {
                self.add(two_levels_less(presence), product);
            }
        }
    }

    /// The liquid of oceans and lakes evaporates into the atmosphere, if the world has one
    fn add_evaporated_liquids(
        &mut self,
        special_traits: &[CelestialBodySpecialTrait],
        hydrosphere: f32,
    ) {
        for special_trait in special_traits {
            // An ocean under the surface counts like one that covers a tenth of the surface.
            let (liquid, covered_surface) = match special_trait {
                CelestialBodySpecialTrait::SubSurfaceOceans(liquid) => (*liquid, 10.0),
                CelestialBodySpecialTrait::Oceans(liquid)
                | CelestialBodySpecialTrait::Lakes(liquid) => (*liquid, hydrosphere),
                _ => continue,
            };
            let presence = if covered_surface < 50.0 {
                ChemicalComponentPresence::Traces
            } else {
                ChemicalComponentPresence::Minor
            };
            self.add(presence, liquid);
            // Some of it is always in the air, even where it can't stay.
            self.gases.push((ChemicalComponentPresence::Traces, liquid));
        }
    }
}

fn one_level_more(presence: ChemicalComponentPresence) -> ChemicalComponentPresence {
    match presence {
        ChemicalComponentPresence::Traces => ChemicalComponentPresence::Minor,
        ChemicalComponentPresence::Minor => ChemicalComponentPresence::Notable,
        ChemicalComponentPresence::Notable => ChemicalComponentPresence::Significant,
        _ => ChemicalComponentPresence::Dominant,
    }
}

pub(super) fn two_levels_less(presence: ChemicalComponentPresence) -> ChemicalComponentPresence {
    match presence {
        ChemicalComponentPresence::Dominant => ChemicalComponentPresence::Notable,
        ChemicalComponentPresence::Significant => ChemicalComponentPresence::Minor,
        _ => ChemicalComponentPresence::Traces,
    }
}

/// Keeps the first entry of each gas and increases its presence for every other one.
fn merge_duplicates(gases: Vec<Gas>) -> Vec<Gas> {
    let mut merged: Vec<Gas> = Vec::new();
    for (presence, gas) in gases {
        match merged.iter_mut().find(|(_, other)| *other == gas) {
            Some(first) => first.0 = one_level_more(first.0),
            None => merged.push((presence, gas)),
        }
    }
    merged
}

fn roll_percentages(
    mut gases: Vec<Gas>,
    rng: &mut SeededDiceRoller,
) -> Vec<(f32, ChemicalComponent)> {
    gases.sort_by_key(|(presence, _)| *presence);
    let mut composition: Vec<(f32, ChemicalComponent)> = gases
        .into_iter()
        .map(|(presence, gas)| {
            let roll = match presence {
                ChemicalComponentPresence::Dominant => rng.roll(1, 3010, 4000),
                ChemicalComponentPresence::Significant => rng.roll(1, 2010, 1000),
                ChemicalComponentPresence::Notable => rng.roll(1, 910, 100),
                ChemicalComponentPresence::Minor => rng.roll(1, 100, 10),
                ChemicalComponentPresence::Traces => rng.roll(1, 15, 0),
            };
            (roll as f32 / 100.0, gas)
        })
        .collect();

    // Scale percentages to make the total sum 100.0
    let total_sum: f32 = composition.iter().map(|(percentage, _)| *percentage).sum();
    let scaling_factor = 99.99 / total_sum;
    for (percentage, _) in &mut composition {
        *percentage *= scaling_factor;
    }

    composition.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(Ordering::Equal));
    composition
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::celestial_body::world::basics::with_ordinary_world;

    #[test]
    fn each_peculiarity_of_a_star_strips_away_some_air() {
        let pressure = |star_traits| {
            with_ordinary_world(star_traits, |basics| {
                let heavy_world = WorldBasics {
                    mass: 25.0,
                    body_type: TelluricBodyComposition::Icy,
                    ..*basics
                };
                let (volcanism_and_tectonics, hydrosphere) = (150.0, 0.0);
                generate_atmospheric_pressure(
                    &heavy_world,
                    CelestialBodyWorldType::Terrestrial,
                    volcanism_and_tectonics,
                    hydrosphere,
                )
            })
        };

        // A heavy, icy world with this much volcanism has the thickest air a terrestrial world can
        // have, whatever it rolls.
        let around_a_quiet_star = pressure(Vec::new());
        assert!(
            (1.2..1.5).contains(&around_a_quiet_star),
            "{around_a_quiet_star}"
        );

        // One peculiarity takes 2 off the roll. Eleven of them always give the thinnest air.
        let around_a_violent_star = pressure(vec![StarPeculiarity::ExcessiveRadiation; 11]);
        assert!(
            (0.5..0.8).contains(&around_a_violent_star),
            "{around_a_violent_star}"
        );
    }
}
