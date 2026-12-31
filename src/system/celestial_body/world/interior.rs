//! The inside of a world: how hot its core is, and the magnetic field, the volcanoes and the moving
//! plates that come from it.

use crate::system::celestial_body::moon::generator::get_major_moons;
use crate::system::celestial_body::telluric::types::TelluricBodyComposition;
use crate::system::celestial_body::traits::types::TelluricCoreDifference;
use crate::system::celestial_body::traits::types::TelluricGeologicActivity;
use crate::system::celestial_body::traits::types::TelluricMagneticFieldDifference;
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::types::CelestialBodySize;
use crate::system::celestial_body::world::basics::WorldBasics;
use crate::system::celestial_body::world::types::CelestialBodyCoreHeat;
use crate::system::celestial_body::world::types::CelestialBodyWorldType;
use crate::system::celestial_body::world::types::MagneticFieldStrength;
use crate::system::orbital_point::types::Orbit;
use seeded_dice_roller::CopyableRollToProcess;
use seeded_dice_roller::CopyableWeightedResult;
use seeded_dice_roller::PreparedRoll;
use seeded_dice_roller::RollMethod;

/// How hot the core still is. Small and old worlds have cooled down the most.
pub(super) fn generate_core_heat(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    special_traits: &[CelestialBodySpecialTrait],
) -> CelestialBodyCoreHeat {
    let &WorldBasics {
        ctx,
        own_orbit,
        distance_from_star,
        size,
        density,
        body_type,
        tidal_heating,
        ..
    } = basics;
    let star_age = ctx.star_age;
    if size == CelestialBodySize::Tiny {
        CelestialBodyCoreHeat::FrozenCore
    } else if world_type == CelestialBodyWorldType::ProtoWorld {
        CelestialBodyCoreHeat::IntenseCore
    } else {
        let mut rng = basics.dice("core");
        let mut core_heat_modifier = 0;
        core_heat_modifier += if size == CelestialBodySize::Puny {
            -100
        } else if size == CelestialBodySize::Tiny {
            -5
        } else if size == CelestialBodySize::Small {
            -2
        } else if size == CelestialBodySize::Standard {
            2
        } else if size == CelestialBodySize::Large {
            3
        } else {
            5
        };
        core_heat_modifier += if special_traits.iter().any(|x| {
            matches!(
                x,
                CelestialBodySpecialTrait::UnusualCore(TelluricCoreDifference::Coreless)
            )
        }) {
            -100
        } else if special_traits.iter().any(|x| {
            matches!(
                x,
                CelestialBodySpecialTrait::UnusualCore(TelluricCoreDifference::Smaller)
            )
        }) {
            -2
        } else if special_traits.iter().any(|x| {
            matches!(
                x,
                CelestialBodySpecialTrait::UnusualCore(TelluricCoreDifference::Larger)
            )
        }) {
            2
        } else {
            0
        };
        core_heat_modifier += if special_traits.iter().any(|x| {
            matches!(
                x,
                CelestialBodySpecialTrait::SpecificGeologicActivity(
                    TelluricGeologicActivity::GeologicallyExtinct
                ) | CelestialBodySpecialTrait::SpecificGeologicActivity(
                    TelluricGeologicActivity::GeologicallyDead
                )
            )
        }) {
            -100
        } else if special_traits.iter().any(|x| {
            matches!(
                x,
                CelestialBodySpecialTrait::SpecificGeologicActivity(
                    TelluricGeologicActivity::GeologicallyActive
                )
            )
        }) {
            5
        } else {
            0
        };
        core_heat_modifier += if star_age < 0.703 {
            5
        } else if star_age < 1.251 {
            3
        } else if star_age < 1.6 {
            1
        } else if star_age < 2.0 {
            0
        } else if star_age < 5.730 {
            -1
        } else if star_age < 7.0 {
            -2
        } else if star_age < 10.0 {
            -3
        } else if star_age < 14.05 {
            -4
        } else if star_age < 20.0 {
            -5
        } else if star_age < 25.0 {
            -6
        } else if star_age < 30.0 {
            -7
        } else if star_age < 35.0 {
            -8
        } else {
            -9
        };
        core_heat_modifier += if body_type == TelluricBodyComposition::Metallic {
            1
        } else if body_type == TelluricBodyComposition::Rocky {
            0
        } else {
            -1
        };
        core_heat_modifier += if density < 3.0 {
            -1
        } else if density > 5.0 {
            1
        } else {
            0
        };
        core_heat_modifier += if distance_from_star <= 0.1 {
            2
        } else if distance_from_star <= 0.5 {
            1
        } else if distance_from_star <= 1.5 {
            0
        } else if distance_from_star <= 5.0 {
            -1
        } else {
            -2
        };
        core_heat_modifier += get_rotation_modifier(own_orbit);
        core_heat_modifier += if own_orbit.eccentricity > 0.3 {
            2
        } else if own_orbit.eccentricity >= 0.1 {
            1
        } else {
            0
        };
        core_heat_modifier += (tidal_heating / 5) as i32;
        // TODO: Lower the results, not enough active cores in systems as old as ours
        let table = CopyableRollToProcess::new(
            vec![
                CopyableWeightedResult::new(CelestialBodyCoreHeat::FrozenCore, 1),
                CopyableWeightedResult::new(CelestialBodyCoreHeat::WarmCore, 4),
                CopyableWeightedResult::new(CelestialBodyCoreHeat::ActiveCore, 6),
                CopyableWeightedResult::new(CelestialBodyCoreHeat::IntenseCore, 1),
            ],
            RollMethod::PreparedRoll(PreparedRoll::new(2, 6, core_heat_modifier)),
        );
        // Unreachable fallback (hardcoded non-empty table): first entry.
        rng.get_result(&table)
            .unwrap_or(table.possible_results[0].result)
    }
}

/// How strong the magnetic field is. A hot core and a fast rotation make it stronger.
pub(super) fn generate_magnetic_field(
    basics: &WorldBasics,
    special_traits: &[CelestialBodySpecialTrait],
    core_heat: CelestialBodyCoreHeat,
) -> MagneticFieldStrength {
    let &WorldBasics {
        own_orbit,
        density,
        size,
        ..
    } = basics;
    let mut rng = basics.dice("mag");

    let mut modifier = if size == CelestialBodySize::Puny {
        -12
    } else if size == CelestialBodySize::Tiny {
        -6
    } else if size == CelestialBodySize::Small {
        -3
    } else if size == CelestialBodySize::Standard {
        0
    } else if size == CelestialBodySize::Large {
        3
    } else {
        18
    };
    modifier += if special_traits.contains(&CelestialBodySpecialTrait::UnusualMagneticField(
        TelluricMagneticFieldDifference::MuchStronger,
    )) {
        12
    } else if special_traits.contains(&CelestialBodySpecialTrait::UnusualMagneticField(
        TelluricMagneticFieldDifference::Stronger,
    )) {
        6
    } else if special_traits.contains(&CelestialBodySpecialTrait::UnusualMagneticField(
        TelluricMagneticFieldDifference::Weaker,
    )) {
        -6
    } else if special_traits.contains(&CelestialBodySpecialTrait::UnusualMagneticField(
        TelluricMagneticFieldDifference::MuchWeaker,
    )) {
        -12
    } else {
        0
    };
    modifier += get_rotation_modifier(own_orbit);
    modifier += if density >= 10.0 {
        5
    } else if density >= 7.0 {
        3
    } else if density >= 5.0 {
        1
    } else {
        0
    };
    modifier += if core_heat == CelestialBodyCoreHeat::IntenseCore {
        9
    } else if core_heat == CelestialBodyCoreHeat::ActiveCore {
        3
    } else if core_heat == CelestialBodyCoreHeat::WarmCore {
        0
    } else {
        -6
    };
    let roll = rng.roll(3, 6, modifier);

    let magnetic_field;
    if roll <= 2 {
        magnetic_field = MagneticFieldStrength::None;
    } else if roll <= 8 {
        magnetic_field = MagneticFieldStrength::Weak;
    } else if roll <= 16 {
        magnetic_field = MagneticFieldStrength::Moderate;
    } else {
        magnetic_field = MagneticFieldStrength::Strong;
    }

    magnetic_field
}

/// The faster a world turns, the more it stirs its core. The rotation is given in days, and is
/// negative for a world that turns backwards.
fn get_rotation_modifier(own_orbit: &Orbit) -> i32 {
    let days_per_turn = own_orbit.rotation.abs();
    if days_per_turn <= 0.3 {
        5
    } else if days_per_turn <= 0.7 {
        3
    } else if days_per_turn <= 1.1 {
        1
    } else {
        0
    }
}

/// How active the volcanoes are, from 0 to 100.
pub(super) fn generate_volcanism(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    special_traits: &[CelestialBodySpecialTrait],
    core_heat: CelestialBodyCoreHeat,
) -> f32 {
    let &WorldBasics {
        ctx,
        moons,
        size,
        gravity,
        tidal_heating,
        ..
    } = basics;
    let star_age = ctx.star_age;
    if world_type == CelestialBodyWorldType::ProtoWorld {
        return 100.0;
    }

    let mut rng = basics.dice("vol");

    let mut modifier = if size == CelestialBodySize::Puny {
        -500
    } else {
        (((gravity / star_age) * 20.0) as i32) - 16
    };
    modifier += if core_heat == CelestialBodyCoreHeat::IntenseCore {
        15
    } else if core_heat == CelestialBodyCoreHeat::ActiveCore {
        10
    } else if core_heat == CelestialBodyCoreHeat::WarmCore {
        5
    } else {
        0
    };
    modifier +=
        if special_traits.contains(&CelestialBodySpecialTrait::SpecificGeologicActivity(
            TelluricGeologicActivity::GeologicallyDead,
        )) || special_traits.contains(&CelestialBodySpecialTrait::SpecificGeologicActivity(
            TelluricGeologicActivity::GeologicallyExtinct,
        )) {
            -500
        } else if special_traits.contains(&CelestialBodySpecialTrait::SpecificGeologicActivity(
            TelluricGeologicActivity::GeologicallyActive,
        )) {
            20
        } else {
            0
        };
    modifier += (tidal_heating * 4) as i32;
    modifier += (get_major_moons(moons).count() * 5) as i32;

    let mut roll = (rng.roll(3, 6, modifier) as f32).max(0.0).min(100.0);
    if roll > 0.01 {
        roll = (roll + (rng.roll(1, 201, -101) as f32) / 100.0)
            .max(0.0)
            .min(100.0);
    }

    roll
}

/// How much the plates move, from 0 to 100.
pub(super) fn generate_tectonic_activity(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    special_traits: &[CelestialBodySpecialTrait],
    core_heat: CelestialBodyCoreHeat,
    hydrosphere: f32,
    volcanism: f32,
) -> f32 {
    let &WorldBasics { moons, size, .. } = basics;
    if world_type == CelestialBodyWorldType::ProtoWorld {
        return 100.0;
    }

    let mut rng = basics.dice("tct");

    let mut modifier = if size == CelestialBodySize::Puny {
        -500
    } else if size == CelestialBodySize::Tiny && core_heat != CelestialBodyCoreHeat::FrozenCore {
        -26
    } else if size == CelestialBodySize::Small && core_heat != CelestialBodyCoreHeat::FrozenCore {
        -18
    } else {
        -6
    };
    modifier +=
        if special_traits.contains(&CelestialBodySpecialTrait::SpecificGeologicActivity(
            TelluricGeologicActivity::GeologicallyDead,
        )) || special_traits.contains(&CelestialBodySpecialTrait::SpecificGeologicActivity(
            TelluricGeologicActivity::GeologicallyExtinct,
        )) {
            -500
        } else if special_traits.contains(&CelestialBodySpecialTrait::SpecificGeologicActivity(
            TelluricGeologicActivity::GeologicallyActive,
        )) {
            5
        } else {
            0
        };
    modifier += if volcanism < 0.01 {
        -8
    } else if volcanism <= 4.0 {
        -4
    } else if volcanism <= 19.0 {
        0
    } else if volcanism <= 54.0 {
        4
    } else {
        8
    };
    modifier += if hydrosphere <= 0.0 {
        -4
    } else if hydrosphere < 50.0 {
        -2
    } else {
        0
    };
    modifier += if get_major_moons(moons).count() > 1 {
        4
    } else if get_major_moons(moons).count() > 0 {
        2
    } else {
        0
    };

    let mut roll = (rng.roll(3, 6, modifier) as f32 * 4.0).max(0.0).min(100.0);
    if roll > 0.01 {
        roll = (roll + (rng.roll(1, 801, -401) as f32) / 100.0)
            .max(0.0)
            .min(100.0);
    }

    roll
}

pub(super) fn set_as_geoactive_if_extreme(
    world_type: CelestialBodyWorldType,
    volcanism: f32,
    tectonics: f32,
) -> CelestialBodyWorldType {
    if world_type != CelestialBodyWorldType::Ocean
        && world_type != CelestialBodyWorldType::Terrestrial
        && world_type != CelestialBodyWorldType::ProtoWorld
        && (volcanism > 55.0 || tectonics > 55.0)
    {
        CelestialBodyWorldType::GeoActive
    } else {
        world_type
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::celestial_body::world::basics::with_ordinary_world;

    #[test]
    fn a_larger_core_is_hotter() {
        let core_heats =
            |special_traits: &[CelestialBodySpecialTrait]| -> Vec<CelestialBodyCoreHeat> {
                with_ordinary_world(Vec::new(), |basics| {
                    (0..50)
                        .map(|id| {
                            let small_world = WorldBasics {
                                id,
                                size: CelestialBodySize::Small,
                                density: 4.0,
                                ..*basics
                            };
                            generate_core_heat(
                                &small_world,
                                CelestialBodyWorldType::Rock,
                                special_traits,
                            )
                        })
                        .collect()
                })
            };

        let ordinary = core_heats(&[]);
        let larger = core_heats(&[CelestialBodySpecialTrait::UnusualCore(
            TelluricCoreDifference::Larger,
        )]);

        assert!(larger.iter().zip(&ordinary).all(|(l, o)| l >= o));
        assert!(larger.iter().zip(&ordinary).any(|(l, o)| l > o));
    }

    #[test]
    fn fast_worlds_have_hotter_cores_and_stronger_fields() {
        let count_strong_fields_and_intense_cores = |rotation| {
            let own_orbit = &Orbit {
                rotation,
                ..Default::default()
            };
            with_ordinary_world(Vec::new(), |basics| {
                let worlds = (0..200).map(|id| WorldBasics {
                    id,
                    own_orbit,
                    ..*basics
                });
                let core_heat = CelestialBodyCoreHeat::ActiveCore;
                let strong_fields = worlds
                    .clone()
                    .map(|world| generate_magnetic_field(&world, &[], core_heat))
                    .filter(|field| *field == MagneticFieldStrength::Strong)
                    .count();
                let intense_cores = worlds
                    .map(|world| generate_core_heat(&world, CelestialBodyWorldType::Rock, &[]))
                    .filter(|heat| *heat == CelestialBodyCoreHeat::IntenseCore)
                    .count();
                (strong_fields, intense_cores)
            })
        };

        let fast = count_strong_fields_and_intense_cores(0.25);
        let slow = count_strong_fields_and_intense_cores(200.0);
        let fast_backwards = count_strong_fields_and_intense_cores(-0.25);
        let slow_backwards = count_strong_fields_and_intense_cores(-200.0);

        assert!(fast.0 > slow.0 && fast.1 > slow.1, "{fast:?}, {slow:?}");
        assert_eq!(fast_backwards, fast);
        assert_eq!(slow_backwards, slow);
    }

    #[test]
    fn more_volcanism_means_more_tectonics() {
        let average_tectonics = |volcanism| {
            with_ordinary_world(Vec::new(), |basics| {
                let total: f32 = (0..200)
                    .map(|id| {
                        generate_tectonic_activity(
                            &WorldBasics { id, ..*basics },
                            CelestialBodyWorldType::Rock,
                            &[],
                            CelestialBodyCoreHeat::ActiveCore,
                            50.0,
                            volcanism,
                        )
                    })
                    .sum();
                total / 200.0
            })
        };

        let averages = [0.0, 2.0, 10.0, 30.0, 60.0].map(average_tectonics);

        assert!(averages.windows(2).all(|w| w[0] < w[1]), "{averages:?}");
    }
}
