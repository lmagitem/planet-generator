//! Checks the rules that every generated system must follow, whatever its seed.

use planet_generator::prelude::*;
use std::rc::Rc;

/// Seeds of the galaxies in which the systems are looked for.
const SEEDS: [&str; 4] = ["rules-0", "rules-1", "rules-2", "rules-3"];
/// Fewer systems than this wouldn't say much about a rule.
const MINIMUM_SYSTEMS: usize = 2_000;

/// Calls the given function for each system of a few crowded places.
fn for_each_system(mut check: impl FnMut(&StarSystem)) {
    let mut systems = 0;
    for seed in SEEDS {
        let settings = GenerationSettings {
            seed: Rc::from(seed),
            sector: SectorSettings {
                max_one_system_per_hex: false,
                density_by_hex_instead_of_parsec: false,
                hex_size: (2, 2, 2),
                flat_map: false,
                ..Default::default()
            },
            ..Default::default()
        };
        let universe = Universe::generate(&settings, &mut Diagnostics::default());
        let neighborhood =
            GalacticNeighborhood::generate(universe, &settings, &mut Diagnostics::default());
        let mut galaxy = Galaxy::generate(neighborhood, 0, &settings);
        for x in [0, 37, 111] {
            let hex = galaxy
                .get_hex(SpaceCoordinates::new(x, 0, 0))
                .expect("the place should be in the galaxy");
            for system in hex.contents.iter().take(400) {
                systems += 1;
                check(system);
            }
        }
    }
    assert!(
        systems >= MINIMUM_SYSTEMS,
        "only {systems} systems were checked"
    );
}

/// The steps between orbits go from 1.4 to 2. Near the star, orbits are at least 0.135 AU apart
/// instead, which can bring two of them a bit closer than 1.4.
#[test]
fn orbits_around_a_star_keep_their_distance() {
    for_each_system(|system| {
        for point in &system.all_objects {
            let AstronomicalObject::Star(star) = &point.object else {
                continue;
            };
            for orbits in point.orbits.windows(2) {
                let (inner, outer) = (orbits[0].average_distance, orbits[1].average_distance);
                assert!(
                    outer >= inner * 1.3,
                    "{} has orbits at {inner} and {outer} AU",
                    star.name
                );
            }
        }
    });
}
