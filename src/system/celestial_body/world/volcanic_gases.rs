//! The gases that the volcanoes of a world throw into its air.

use crate::system::celestial_body::telluric::types::TelluricBodyComposition;
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::world::air::{two_levels_less, Gas};
use crate::system::celestial_body::world::basics::WorldBasics;
use crate::system::celestial_body::world::utils::has_element_in_normal_amount_or_more;
use crate::system::contents::elements::ChemicalComponent::{self, *};
use crate::system::contents::elements::ChemicalComponentPresence;
use crate::system::contents::elements::ElementPresenceOccurrence;
use seeded_dice_roller::SeededDiceRoller;

/// Gases that come out together. Some of them need a second element to form.
type GasGroup = &'static [(ChemicalComponent, Option<ChemicalComponent>)];

/// The gases that an abundant element produces.
#[rustfmt::skip]
static PRODUCED_FROM: [(ChemicalComponent, GasGroup); 28] = [
    (Sulfur, &[(SulfurDioxide, None), (HydrogenSulfide, None)]),
    (Carbon, &[(CarbonDioxide, None), (Methane, None)]),
    (Oxygen, &[(SulfurDioxide, None), (CarbonDioxide, None), (Water, None)]),
    (Iron, &[(IronOxide, None), (IronSulfide, Some(Sulfur))]),
    (Silicon, &[(SiliconDioxide, None)]),
    (Aluminum, &[(AluminiumOxide, None), (Silicates, None)]),
    (Calcium, &[(CalciumOxide, None)]),
    (Magnesium, &[(MagnesiumOxide, None)]),
    (Sodium, &[(SodiumChloride, None), (SodiumOxide, None)]),
    (Potassium, &[(PotassiumChloride, None), (PotassiumOxide, None)]),
    (Titanium, &[(TitaniumDioxide, None), (TitaniumTetrachloride, Some(Chlorine))]),
    (Phosphorus, &[(PhosphorusPentoxide, None)]),
    (Manganese, &[(ManganeseDioxide, None), (ManganeseOxide, None)]),
    (Nickel, &[(NickelOxide, None), (NickelSulfide, Some(Sulfur))]),
    (Chromium, &[(ChromiumOxide, None), (ChromiumChloride, Some(Chlorine))]),
    (Argon, &[(Argon, None)]),
    (Helium, &[(Helium, None)]),
    (Neon, &[(Neon, None)]),
    // Ice Planet Elements
    (Water, &[(Water, None)]),
    (CarbonDioxide, &[(CarbonDioxide, None)]),
    (Methane, &[(Methane, None), (Ethane, None)]),
    (Ammonia, &[(NitricOxide, None), (NitrogenDioxide, None)]),
    (CarbonMonoxide, &[(CarbonDioxide, None), (Methane, None)]),
    (Hydrogen, &[(HydrogenSulfide, None), (Water, None)]),
    (Nitrogen, &[(NitrogenDioxide, None), (NitricAcid, Some(Water))]),
    (SulfurDioxide, &[(SulfurDioxide, None), (SulfuricAcid, None)]),
    (HydrogenSulfide, &[(SulfurDioxide, None), (SulfuricAcid, None)]),
    (Methanol, &[(CarbonDioxide, None), (Water, None), (Methane, None), (Methanol, None)]),
];

/// What an element produces. One that isn't in the table produces the same as the last element of
/// the table that it is related to.
fn gases_produced_from(element: ChemicalComponent) -> Option<GasGroup> {
    let mut rows = PRODUCED_FROM.iter();
    rows.clone()
        .find(|(listed, _)| *listed == element)
        .or_else(|| rows.rfind(|(listed, _)| element.is_related_element(listed)))
        .map(|(_, gases)| *gases)
}

/// The gases that come out of the volcanoes of a world, in the order in which they reach the air.
pub(super) fn generate_volcanic_gases(
    basics: &WorldBasics,
    special_traits: &[CelestialBodySpecialTrait],
    volcanism: f32,
    rng: &mut SeededDiceRoller,
) -> Vec<Gas> {
    let has = |element| has_element_in_normal_amount_or_more(special_traits, element);
    let strength = if volcanism <= 30.0 {
        1
    } else if volcanism <= 55.0 {
        2
    } else if volcanism <= 75.0 {
        3
    } else {
        4
    };
    let mut ejected: Vec<(GasGroup, ChemicalComponentPresence)> = Vec::new();

    // For a start, if there is an abundance of specific elements in the system, add them if applicable
    for special_trait in special_traits {
        let CelestialBodySpecialTrait::UnusualElementPresence((element, amount)) = special_trait
        else {
            continue;
        };
        let abundance = match amount {
            ElementPresenceOccurrence::High => 1,
            ElementPresenceOccurrence::VeryHigh => 2,
            ElementPresenceOccurrence::Omnipresence => 3,
            _ => continue,
        };
        let presence = match strength * abundance {
            1 => ChemicalComponentPresence::Traces,
            2 => ChemicalComponentPresence::Minor,
            3 => ChemicalComponentPresence::Notable,
            4 => ChemicalComponentPresence::Significant,
            _ => ChemicalComponentPresence::Dominant,
        };
        if let Some(gases) = gases_produced_from(*element) {
            ejected.push((gases, presence));
        }
    }
    // Biggest ones first
    ejected.sort_by_key(|(_, presence)| *presence);

    // Add default compounds ejected by volcanism if the list was empty
    if ejected.is_empty() {
        let presence = ChemicalComponentPresence::Dominant;
        if basics.body_type == TelluricBodyComposition::Icy && rng.roll(1, 3, 0) < 3 && has(Water) {
            ejected.push((&[(Water, None)], presence));
        } else if rng.roll(1, 3, 0) < 3 && basics.tidal_heating > 3 && has(Sulfur) {
            ejected.push((&[(SulfurDioxide, None), (HydrogenSulfide, None)], presence));
        } else if has(CarbonDioxide) {
            ejected.push((&[(CarbonDioxide, None)], presence));
        }
    }

    let mut gases = Vec::new();
    for (group, mut presence) in ejected {
        for (gas, needed) in group {
            // If there is no element presence condition, or the needed element is found
            if needed.map_or(true, has) {
                gases.push((presence, *gas));
                // Reduce the presence for the next turn
                presence = two_levels_less(presence);
            }
        }
    }
    gases
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::celestial_body::world::basics::with_ordinary_world;
    use ChemicalComponentPresence::*;

    #[test]
    fn abundant_elements_decide_what_volcanoes_throw_out() {
        with_ordinary_world(Vec::new(), |basics| {
            let gases = |element, amount, volcanism| {
                let unusual_element =
                    CelestialBodySpecialTrait::UnusualElementPresence((element, amount));
                generate_volcanic_gases(
                    basics,
                    &[unusual_element],
                    volcanism,
                    &mut basics.dice("test"),
                )
            };

            // Weak volcanoes only add traces. Strong ones give most of the air where an element is
            // everywhere.
            assert_eq!(
                gases(Carbon, ElementPresenceOccurrence::High, 10.0),
                [(Traces, CarbonDioxide), (Traces, Methane)]
            );
            assert_eq!(
                gases(Carbon, ElementPresenceOccurrence::Omnipresence, 80.0),
                [(Dominant, CarbonDioxide), (Notable, Methane)]
            );
            // An element that is rare produces nothing, so the usual carbon dioxide comes out.
            assert_eq!(
                gases(Carbon, ElementPresenceOccurrence::Low, 80.0),
                [(Dominant, CarbonDioxide)]
            );
        });
    }
}
