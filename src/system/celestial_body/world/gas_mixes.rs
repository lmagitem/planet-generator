//! The mixes of gases that most of a world's air can consist of, and how likely each one is.

use crate::system::celestial_body::telluric::types::TelluricBodyComposition;
use crate::system::celestial_body::world::air::Gas;
use crate::system::celestial_body::world::basics::WorldBasics;
use crate::system::celestial_body::world::gas_mixes::Dominance::*;
use crate::system::contents::elements::ChemicalComponent::{self, *};
use crate::system::contents::elements::ChemicalComponentPresence;
use crate::system::contents::elements::MOST_COMMON_ELEMENTS;
use crate::system::star::types::StarSpectralType;
use crate::system::types::SystemPeculiarity;
use seeded_dice_roller::SeededDiceRoller;
use std::ops::RangeInclusive;

/// How often the main gas of a mix is dominant. The rest of the time, it is only significant.
enum Dominance {
    Always,
    HalfOfTheTime,
    OneTimeInFour,
}

struct GasMix {
    main: ChemicalComponent,
    dominance: Dominance,
    /// Gases that are always there in a significant amount.
    companions: &'static [ChemicalComponent],
    /// Gases that come along on some results of a ten-sided die. A 10 gives none of these, but a few
    /// others drawn at random.
    extras: &'static [(RangeInclusive<i64>, &'static [ChemicalComponent])],
    /// The extra gases are minor in most mixes. In air of neon or helium, there is more of them.
    has_large_extras: bool,
}

const fn mix(
    main: ChemicalComponent,
    dominance: Dominance,
    companions: &'static [ChemicalComponent],
    extras: &'static [(RangeInclusive<i64>, &'static [ChemicalComponent])],
) -> GasMix {
    GasMix {
        main,
        dominance,
        companions,
        extras,
        has_large_extras: false,
    }
}

impl GasMix {
    const fn with_large_extras(mut self) -> Self {
        self.has_large_extras = true;
        self
    }
}

/// Heavy worlds roll higher than light ones, so the lightest gases come last: they are the hardest to
/// hold.
#[rustfmt::skip]
static MIXES: [GasMix; 13] = [
    // Carbon dioxide with oxygen
    mix(CarbonDioxide, HalfOfTheTime, &[Oxygen], &[(1..=2, &[SulfurDioxide])]),
    // Carbon dioxide
    mix(CarbonDioxide, Always, &[], &[(1..=4, &[SulfurDioxide])]),
    // Carbon dioxide and nitrogen
    mix(CarbonDioxide, HalfOfTheTime, &[Nitrogen], &[(8..=9, &[Methane])]),
    // Carbon dioxide, water and nitrogen
    mix(
        CarbonDioxide, OneTimeInFour, &[Water, Nitrogen],
        &[(5..=6, &[Methane]), (7..=8, &[Ammonia]), (9..=9, &[Methane, Ammonia])],
    ),
    // Water with oxygen
    mix(Water, HalfOfTheTime, &[Oxygen], &[(7..=9, &[Nitrogen])]),
    // Water, carbon dioxide, nitrogen
    mix(Water, OneTimeInFour, &[CarbonDioxide, Nitrogen], &[(8..=9, &[Methane])]),
    // Nitrogen with water
    mix(Nitrogen, HalfOfTheTime, &[Water], &[(7..=9, &[Ammonia])]),
    // Nitrogen
    mix(Nitrogen, Always, &[], &[(4..=7, &[Water]), (8..=9, &[Water, Ammonia])]),
    // Nitrogen with carbon monoxide
    mix(Nitrogen, HalfOfTheTime, &[CarbonMonoxide], &[(8..=9, &[Methane])]),
    // Carbon monoxide
    mix(CarbonMonoxide, Always, &[], &[(8..=9, &[Methane])]),
    // Neon
    mix(Neon, Always, &[], &[(2..=9, &[Helium, Hydrogen])]).with_large_extras(),
    // Helium
    mix(Helium, Always, &[], &[(2..=9, &[Hydrogen])]).with_large_extras(),
    // Hydrogen and helium
    mix(Hydrogen, HalfOfTheTime, &[Helium], &[]),
];

/// Around cool stars, this mix often takes the place of carbon dioxide and nitrogen.
#[rustfmt::skip]
static METHANE_AND_OXYGEN: GasMix =
    mix(Methane, HalfOfTheTime, &[Oxygen], &[(4..=7, &[Water]), (8..=9, &[Water, Ammonia])]);

/// The highest roll for no mix at all, then for each mix except the last. Higher rolls give the last
/// one.
type Limits = [i64; 13];

const CARBON_RICH_SYSTEM: Limits = [10, 11, 12, 15, 16, 17, 18, 19, 39, 59, 79, 84, 94];
const METALLIC: Limits = [4, 14, 39, 59, 62, 63, 64, 69, 89, 92, 94, 95, 99];
const ROCKY: Limits = [9, 14, 44, 54, 59, 64, 69, 74, 84, 87, 89, 90, 94];
const ICY: Limits = [1, 5, 9, 14, 19, 29, 39, 49, 64, 72, 80, 85, 89];

/// The gases of a mix that suits the world.
pub(super) fn generate_gas_mix(basics: &WorldBasics, rng: &mut SeededDiceRoller) -> Vec<Gas> {
    match pick_mix(basics, rng) {
        Some(mix) => mix.roll_gases(basics, rng),
        None => Vec::new(),
    }
}

/// Picks a mix, or none for the lowest rolls, where the amount of gas is negligible.
fn pick_mix(basics: &WorldBasics, rng: &mut SeededDiceRoller) -> Option<&'static GasMix> {
    let &WorldBasics {
        ctx,
        mass,
        body_type,
        ..
    } = basics;
    let is_carbon_rich_system = ctx
        .system
        .system_traits
        .contains(&SystemPeculiarity::CarbonRich);
    let limits = match body_type {
        _ if is_carbon_rich_system => CARBON_RICH_SYSTEM,
        TelluricBodyComposition::Metallic => METALLIC,
        TelluricBodyComposition::Rocky => ROCKY,
        TelluricBodyComposition::Icy => ICY,
    };
    let modifier = if mass > 1.0 {
        (mass * 5.0) as i32
    } else if mass != 0.0 {
        -(1.0 / mass) as i32
    } else {
        0
    };
    let roll = rng.roll(1, 100, modifier);
    let position = limits.partition_point(|limit| roll > *limit);
    let mix = &MIXES[position.checked_sub(1)?];

    let is_cool_star = matches!(
        ctx.star_type,
        StarSpectralType::M(_)
            | StarSpectralType::L(_)
            | StarSpectralType::T(_)
            | StarSpectralType::Y(_)
    );
    let can_be_methane = mix.main == CarbonDioxide && mix.companions.contains(&Nitrogen);
    if is_cool_star && can_be_methane {
        // Two times out of three in carbon-rich systems, half of the time elsewhere
        let is_methane = if is_carbon_rich_system {
            rng.roll(1, 3, 0) != 3
        } else {
            rng.roll(1, 2, 0) != 2
        };
        if is_methane {
            return Some(&METHANE_AND_OXYGEN);
        }
    }
    Some(mix)
}

impl GasMix {
    /// Rolls the main gas first, then its companions and the extra ones.
    fn roll_gases(&self, basics: &WorldBasics, rng: &mut SeededDiceRoller) -> Vec<Gas> {
        let is_dominant = match self.dominance {
            Always => true,
            HalfOfTheTime => rng.gen_bool(),
            OneTimeInFour => rng.roll(1, 4, 0) == 1,
        };
        let main_presence = if is_dominant {
            ChemicalComponentPresence::Dominant
        } else {
            ChemicalComponentPresence::Significant
        };
        let mut gases = vec![(main_presence, self.main)];
        for gas in self.companions {
            gases.push((ChemicalComponentPresence::Significant, *gas));
        }

        let roll = rng.roll(1, 10, 0);
        let extras = self.extras.iter().find(|(rolls, _)| rolls.contains(&roll));
        for gas in extras.map_or(&[][..], |(_, extras)| extras) {
            let presence = if !self.has_large_extras {
                ChemicalComponentPresence::Minor
            } else if rng.gen_bool() {
                ChemicalComponentPresence::Notable
            } else {
                ChemicalComponentPresence::Significant
            };
            gases.push((presence, *gas));
        }
        if roll == 10 {
            gases.extend(roll_flavor_gases(&mut basics.dice("atcmp_flavor")));
        }
        gases
    }
}

/// One to three gases drawn at random.
fn roll_flavor_gases(rng: &mut SeededDiceRoller) -> Vec<Gas> {
    let number_of_gases = rng.roll(1, 3, 0);
    (0..number_of_gases)
        .map(|_| {
            let position = rng.roll(1, MOST_COMMON_ELEMENTS.len() as u32, -1);
            let presence = match rng.roll(1, 2, 0) {
                1 => ChemicalComponentPresence::Minor,
                _ => ChemicalComponentPresence::Traces,
            };
            (presence, MOST_COMMON_ELEMENTS[position as usize])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::celestial_body::world::basics::with_ordinary_world;

    #[test]
    fn every_mix_has_a_roll() {
        for limits in [CARBON_RICH_SYSTEM, METALLIC, ROCKY, ICY] {
            assert!(
                limits.windows(2).all(|pair| pair[0] < pair[1]),
                "{limits:?}"
            );
            assert!(limits[12] < 100, "{limits:?}");
        }
    }

    #[test]
    fn methane_rarely_comes_with_ammonia() {
        let is_the_mix = |mix: &&GasMix| mix.companions == [Water, Nitrogen];
        let mix = MIXES.iter().find(is_the_mix).expect("It is in the list");
        let airs_with_both = with_ordinary_world(Vec::new(), |basics| {
            let mut rng = basics.dice("test");
            (0..1000)
                .filter(|_| {
                    let gases = mix.roll_gases(basics, &mut rng);
                    [Methane, Ammonia]
                        .iter()
                        .all(|gas| gases.iter().any(|(_, present)| present == gas))
                })
                .count()
        });

        // One roll out of ten gives both.
        assert!((50..150).contains(&airs_with_both), "{airs_with_both}");
    }
}
