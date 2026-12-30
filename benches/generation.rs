//! Criterion benchmarks for the generation hot paths.
//!
//! Modelled on the `generate_example_systems` test in `src/lib.rs`: fixed seed, default
//! settings with `use_ours` universe/galaxy, no `only_interesting` filtering.

use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use planet_generator::prelude::*;
use std::hint::black_box;
use std::rc::Rc;
use std::time::Duration;

const BENCH_SEED: &str = "bench-fixed-seed";

/// Fixed system coordinates for `system_generation`, probed once with the same
/// settings this bench uses (fixed seed, ours-based universe/galaxy, system
/// index 0). Profiles (stars / non-star bodies / total orbital points):
/// - `(0, 0, 0)`: 1 star, 1 body, 2 objects — single-star sparse (the historical bench coord).
/// - `(50, 10, 0)`: 1 star, 0 bodies, 1 object — single-star, bare.
/// - `(-120, -30, 0)`: 2 stars, 0 bodies, 4 objects — sparse binary.
/// - `(-5, -200, 0)`: 3 stars, 0 bodies, 5 objects — trinary.
/// - `(300, 300, 0)`: 4 stars, 0 bodies, 7 objects — quadruple.
/// - `(7, 3, 0)`: 2 stars, 2 bodies, 10 objects — moderate binary.
/// - `(88, -44, 0)`: 2 stars, 4 bodies, 7 objects — moderate binary.
/// - `(25, -75, 0)`: 2 stars, 25 bodies, 31 objects — body-rich binary.
///
/// The list must stay stable: changing it re-rolls which systems get benched.
const SYSTEM_COORDS: &[(i64, i64, i64)] = &[
    (0, 0, 0),
    (50, 10, 0),
    (-120, -30, 0),
    (-5, -200, 0),
    (300, 300, 0),
    (7, 3, 0),
    (88, -44, 0),
    (25, -75, 0),
];

/// Settings matching the example-systems test: fixed seed, ours-based universe and galaxy.
fn bench_settings() -> GenerationSettings {
    GenerationSettings {
        seed: Rc::from(BENCH_SEED),
        universe: UniverseSettings {
            use_ours: true,
            ..Default::default()
        },
        galaxy: GalaxySettings {
            use_ours: true,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Runs the full chain: universe, galactic neighborhood, galaxy.
fn build_galaxy(settings: &GenerationSettings) -> Galaxy {
    let universe = Universe::generate(settings, &mut Diagnostics::default());
    let neighborhood =
        GalacticNeighborhood::generate(universe, settings, &mut Diagnostics::default());
    Galaxy::generate(neighborhood, 0, settings)
}

fn bench_galaxy_generation(c: &mut Criterion) {
    c.bench_function("galaxy_generation", |b| {
        b.iter_batched(
            bench_settings,
            |settings| black_box(build_galaxy(&settings)),
            BatchSize::SmallInput,
        )
    });
}

fn bench_hex_generation(c: &mut Criterion) {
    let mut group = c.benchmark_group("hex_generation");
    let settings = bench_settings();
    for (x, y, z) in [(0, 0, 0), (50, 10, 0), (-120, -30, 0)] {
        group.bench_function(format!("({x},{y},{z})"), |b| {
            b.iter_batched(
                || build_galaxy(&settings),
                |mut galaxy| {
                    // Cold-cache hex lookup: the galaxy rebuild stays in the
                    // untimed setup, only the lookup is timed. `get_hex`
                    // returns a reference; it cannot escape the batched
                    // closure, so it is black-boxed in place (no clone).
                    black_box(
                        galaxy
                            .get_hex(black_box(SpaceCoordinates::new(x, y, z)))
                            .expect("Should have returned an hex."),
                    );
                },
                BatchSize::SmallInput,
            )
        });
    }
    group.finish();
}

fn bench_system_generation(c: &mut Criterion) {
    let settings = bench_settings();
    let base_galaxy = build_galaxy(&settings);
    let mut group = c.benchmark_group("system_generation");
    for &(x, y, z) in SYSTEM_COORDS {
        let coord = SpaceCoordinates::new(x, y, z);
        group.bench_function(format!("({x},{y},{z})"), |b| {
            b.iter_batched(
                || {
                    let mut galaxy = base_galaxy.clone();
                    let sub_sector = galaxy
                        .get_division_at_level(coord, 1)
                        .expect("Should have returned a sub-sector.")
                        .clone();
                    let hex = galaxy
                        .get_hex(coord)
                        .expect("Should have returned an hex.")
                        .clone();
                    (galaxy, hex, sub_sector)
                },
                |(mut galaxy, hex, sub_sector)| {
                    black_box(StarSystem::generate(
                        0,
                        black_box(coord),
                        &hex,
                        &sub_sector,
                        &mut galaxy,
                    ))
                },
                BatchSize::SmallInput,
            )
        });
    }
    group.finish();
}

/// The whole path of a game that shows one system: from the settings to a finished system with
/// planets, nothing built beforehand.
/// - `all_galaxies`: `Generator::generate`, which builds every galaxy of the neighborhood (38 with
///   `use_ours`), then one hex of the first galaxy.
/// - `one_galaxy`: the same hex, with only its own galaxy built.
fn bench_nothing_to_system(c: &mut Criterion) {
    // The body-rich binary of `SYSTEM_COORDS`.
    let coord = SpaceCoordinates::new(25, -75, 0);
    let system_in = |galaxy: &mut Galaxy| {
        let hex = galaxy
            .get_hex(black_box(coord))
            .expect("Should have returned an hex.");
        assert!(
            hex.contents[0].all_objects.len() > 1,
            "The benched hex should contain a system with planets."
        );
        black_box(hex);
    };

    let mut group = c.benchmark_group("nothing_to_system");
    group.bench_function("all_galaxies", |b| {
        b.iter_batched(
            bench_settings,
            |settings| {
                let mut generated =
                    Generator::generate(settings).expect("The bench settings should be valid.");
                system_in(&mut generated.galaxies[0]);
                generated
            },
            BatchSize::SmallInput,
        )
    });
    group.bench_function("one_galaxy", |b| {
        b.iter_batched(
            bench_settings,
            |settings| {
                settings
                    .validate()
                    .expect("The bench settings should be valid.");
                let mut galaxy = build_galaxy(&settings);
                system_in(&mut galaxy);
                galaxy
            },
            BatchSize::SmallInput,
        )
    });
    group.finish();
}

fn bench_region_map(c: &mut Criterion) {
    let start = SpaceCoordinates::new(-10000, -10000, -50);
    let end = SpaceCoordinates::new(10000, 10000, 50);
    let mut group = c.benchmark_group("region_lookup");

    // Galaxies share the drawings of the default maps. To measure the drawing itself, "build" needs a map that isn't
    // one of them: a line break at the end is enough for that.
    let own_map = format!("{DEFAULT_REGION_MAP_SPIRAL}\n");
    for (name, svg) in [
        ("build", own_map.as_str()),
        ("build_default", DEFAULT_REGION_MAP_SPIRAL),
    ] {
        group.bench_function(name, |b| {
            b.iter(|| {
                black_box(
                    GalacticRegionMap::build(&[svg.to_string()], black_box(start), black_box(end))
                        .expect("Should have built a region map."),
                )
            })
        });
    }

    let map = GalacticRegionMap::build(&[DEFAULT_REGION_MAP_SPIRAL.to_string()], start, end)
        .expect("Should have built a region map.");
    group.bench_function("region_at", |b| {
        b.iter(|| black_box(map.region_at(black_box(SpaceCoordinates::new(3500, -1200, 0)))))
    });

    group.finish();
}

criterion_group! {
    name = benches;
    config = Criterion::default()
        .sample_size(10)
        .measurement_time(Duration::from_secs(2))
        .warm_up_time(Duration::from_millis(500));
    targets = bench_galaxy_generation, bench_hex_generation, bench_system_generation, bench_region_map,
        bench_nothing_to_system
}
criterion_main!(benches);
