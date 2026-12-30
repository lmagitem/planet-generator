//! The peculiarities of rocky, metallic and icy bodies, such as a slow rotation, an extreme axial tilt or flat
//! terrain. The size of a body decides how likely each of them is.

use crate::system::celestial_body::traits::types::{
    TelluricAxialTiltDifference, TelluricCoreDifference, TelluricGeologicActivity,
    TelluricMagneticFieldDifference, TelluricRotationDifference, TelluricTerrainRelief,
    TelluricVolatileDensityDifference,
};
use crate::system::celestial_body::traits::CelestialBodySpecialTrait::{
    self, SpecificGeologicActivity, SpecificTerrainRelief, UnusualAxialTilt, UnusualCore,
    UnusualMagneticField, UnusualRotation, UnusualVolatileDensity,
};
use crate::system::celestial_body::types::CelestialBodySize;
use crate::system::star::types::StarGenContext;
use seeded_dice_roller::SeededDiceRoller;
use std::fmt::Write as _;
use std::mem::discriminant;
use Peculiarity::{Density, MagneticField, Trait};

#[derive(Clone, Copy)]
enum Peculiarity {
    Trait(CelestialBodySpecialTrait),
    /// A magnetic field that is weaker or stronger than usual.
    MagneticField,
    /// How much denser than usual the body is, in g/cm³. Negative if it is less dense.
    Density(f64),
}

const POOR_IN_VOLATILES: Peculiarity = Trait(UnusualVolatileDensity(
    TelluricVolatileDensityDifference::Poor,
));
const RICH_IN_VOLATILES: Peculiarity = Trait(UnusualVolatileDensity(
    TelluricVolatileDensityDifference::Rich,
));
const SLOW_ROTATION: Peculiarity = Trait(UnusualRotation(TelluricRotationDifference::Slow));
const FAST_ROTATION: Peculiarity = Trait(UnusualRotation(TelluricRotationDifference::Fast));
const MINIMAL_TILT: Peculiarity = Trait(UnusualAxialTilt(TelluricAxialTiltDifference::Minimal));
const EXTREME_TILT: Peculiarity = Trait(UnusualAxialTilt(TelluricAxialTiltDifference::Extreme));
const SMALLER_CORE: Peculiarity = Trait(UnusualCore(TelluricCoreDifference::Smaller));
const LARGER_CORE: Peculiarity = Trait(UnusualCore(TelluricCoreDifference::Larger));
const GEOLOGICALLY_DEAD: Peculiarity = Trait(SpecificGeologicActivity(
    TelluricGeologicActivity::GeologicallyDead,
));
const GEOLOGICALLY_EXTINCT: Peculiarity = Trait(SpecificGeologicActivity(
    TelluricGeologicActivity::GeologicallyExtinct,
));
const GEOLOGICALLY_ACTIVE: Peculiarity = Trait(SpecificGeologicActivity(
    TelluricGeologicActivity::GeologicallyActive,
));
const FLAT_TERRAIN: Peculiarity = Trait(SpecificTerrainRelief(TelluricTerrainRelief::FlatTerrain));
const EQUATORIAL_RIDGE: Peculiarity = Trait(SpecificTerrainRelief(
    TelluricTerrainRelief::EquatorialRidge,
));
const VARIED_TERRAIN: Peculiarity =
    Trait(SpecificTerrainRelief(TelluricTerrainRelief::VariedTerrain));
const LESS_DENSE: Peculiarity = Density(-1.0);
const DENSER: Peculiarity = Density(1.0);

/// The possible peculiarities, each with the highest roll out of 120 that gives it. Rolls above the last line leave
/// the body ordinary. If the body already has a trait of the same kind, the next line is used instead.
type PeculiarityTable = [(i64, Peculiarity)];

const LARGE_OR_BIGGER: &PeculiarityTable = &[
    (2, POOR_IN_VOLATILES),
    (29, RICH_IN_VOLATILES),
    (32, SLOW_ROTATION),
    (37, FAST_ROTATION),
    (40, MINIMAL_TILT),
    (49, EXTREME_TILT),
    (53, SMALLER_CORE),
    (55, LARGER_CORE),
    (59, GEOLOGICALLY_DEAD),
    (69, GEOLOGICALLY_EXTINCT),
    (74, GEOLOGICALLY_ACTIVE),
    (79, MagneticField),
    (84, LESS_DENSE),
    (87, DENSER),
    (96, FLAT_TERRAIN),
    (98, EQUATORIAL_RIDGE),
    (99, VARIED_TERRAIN),
];

const STANDARD_OR_SMALL: &PeculiarityTable = &[
    (4, POOR_IN_VOLATILES),
    (14, RICH_IN_VOLATILES),
    (19, SLOW_ROTATION),
    (24, FAST_ROTATION),
    (29, MINIMAL_TILT),
    (34, EXTREME_TILT),
    (39, SMALLER_CORE),
    (42, LARGER_CORE),
    (44, GEOLOGICALLY_DEAD),
    (49, GEOLOGICALLY_EXTINCT),
    (64, GEOLOGICALLY_ACTIVE),
    (76, MagneticField),
    (81, LESS_DENSE),
    (86, DENSER),
    (96, FLAT_TERRAIN),
    (98, EQUATORIAL_RIDGE),
    (99, VARIED_TERRAIN),
];

const TINY: &PeculiarityTable = &[
    (9, POOR_IN_VOLATILES),
    (14, RICH_IN_VOLATILES),
    (24, SLOW_ROTATION),
    (29, FAST_ROTATION),
    (39, MINIMAL_TILT),
    (44, EXTREME_TILT),
    (49, SMALLER_CORE),
    (54, LARGER_CORE),
    (59, GEOLOGICALLY_DEAD),
    (67, GEOLOGICALLY_EXTINCT),
    (69, GEOLOGICALLY_ACTIVE),
    (74, MagneticField),
    (79, LESS_DENSE),
    (84, DENSER),
    (89, FLAT_TERRAIN),
    (98, EQUATORIAL_RIDGE),
    (99, VARIED_TERRAIN),
];

const PUNY: &PeculiarityTable = &[
    (10, SLOW_ROTATION),
    (19, FAST_ROTATION),
    (29, MINIMAL_TILT),
    (34, EXTREME_TILT),
    (44, MagneticField),
    (59, LESS_DENSE),
    (64, DENSER),
    (69, FLAT_TERRAIN),
    (98, VARIED_TERRAIN),
];

/// Rolls the peculiarities of a body. Most become special traits, but an unusual density shifts the range of its
/// possible densities instead.
pub(crate) fn generate_peculiarities(
    ctx: &StarGenContext,
    body_id: u32,
    size: CelestialBodySize,
    min_density: &mut f64,
    max_density: &mut f64,
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
) {
    let mut rng = ctx.system.with_step(&ctx.system.settings.seed, |step| {
        let _ = write!(
            step,
            "sys_{}_{}_str_{}_bdy{}_spec",
            ctx.system.coord, ctx.system.system_index, ctx.star_id, body_id
        );
    });
    roll_peculiarities(
        &mut rng,
        get_table(size),
        min_density,
        max_density,
        special_traits,
    );
}

fn get_table(size: CelestialBodySize) -> &'static PeculiarityTable {
    match size {
        CelestialBodySize::Hypergiant
        | CelestialBodySize::Supergiant
        | CelestialBodySize::Giant
        | CelestialBodySize::Large => LARGE_OR_BIGGER,
        CelestialBodySize::Standard | CelestialBodySize::Small => STANDARD_OR_SMALL,
        CelestialBodySize::Tiny => TINY,
        CelestialBodySize::Puny => PUNY,
    }
}

fn roll_peculiarities(
    rng: &mut SeededDiceRoller,
    table: &PeculiarityTable,
    min_density: &mut f64,
    max_density: &mut f64,
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
) {
    let mut rolls_again = true;
    while rolls_again {
        let mut roll = rng.roll(1, 121, 0);
        // Each 121 grants one more roll, so a few bodies have several peculiarities.
        rolls_again = roll > 120;
        if rolls_again {
            roll = rng.roll(1, 120, 0);
        }
        match find_peculiarity(table, roll, special_traits) {
            Some(Trait(special_trait)) => special_traits.push(special_trait),
            Some(MagneticField) => {
                special_traits.push(UnusualMagneticField(roll_magnetic_field(rng)));
            }
            Some(Density(difference)) => {
                *min_density += difference;
                *max_density += difference;
            }
            None => {}
        }
    }
}

fn find_peculiarity(
    table: &PeculiarityTable,
    roll: i64,
    special_traits: &[CelestialBodySpecialTrait],
) -> Option<Peculiarity> {
    table
        .iter()
        .find(|(limit, peculiarity)| roll <= *limit && !is_taken(*peculiarity, special_traits))
        .map(|(_, peculiarity)| *peculiarity)
}

/// Whether the body already has a trait of the same kind: it can't turn both slower and faster than usual.
fn is_taken(peculiarity: Peculiarity, special_traits: &[CelestialBodySpecialTrait]) -> bool {
    match peculiarity {
        Trait(new) => special_traits
            .iter()
            .any(|existing| discriminant(existing) == discriminant(&new)),
        MagneticField => special_traits
            .iter()
            .any(|existing| matches!(existing, UnusualMagneticField(_))),
        Density(_) => false,
    }
}

fn roll_magnetic_field(rng: &mut SeededDiceRoller) -> TelluricMagneticFieldDifference {
    match rng.roll(1, 4, 0) {
        ..=1 => TelluricMagneticFieldDifference::MuchWeaker,
        2 => TelluricMagneticFieldDifference::Weaker,
        3 => TelluricMagneticFieldDifference::Stronger,
        4.. => TelluricMagneticFieldDifference::MuchStronger,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_that_the_body_has_leaves_its_rolls_to_the_next_line() {
        let poor = UnusualVolatileDensity(TelluricVolatileDensityDifference::Poor);
        let slow = UnusualRotation(TelluricRotationDifference::Slow);
        let given = |special_traits: &[_]| match find_peculiarity(TINY, 9, special_traits) {
            Some(Trait(special_trait)) => special_trait,
            _ => panic!("A roll of 9 should give a trait."),
        };
        assert_eq!(given(&[]), poor);
        assert_eq!(given(&[poor]), slow);
    }

    #[test]
    fn every_line_of_a_table_can_be_rolled() {
        for table in [LARGE_OR_BIGGER, STANDARD_OR_SMALL, TINY, PUNY] {
            let limits: Vec<i64> = table.iter().map(|(limit, _)| *limit).collect();
            assert!(limits.windows(2).all(|w| w[0] < w[1]), "{limits:?}");
        }
    }

    #[test]
    fn a_roll_of_100_or_more_gives_nothing() {
        for table in [LARGE_OR_BIGGER, STANDARD_OR_SMALL, TINY, PUNY] {
            assert!(find_peculiarity(table, 100, &[]).is_none());
        }
    }
}
