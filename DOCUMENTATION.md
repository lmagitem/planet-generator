# Documentation

How to use `planet_generator` to build universes, galaxies, sectors,
star systems and planets. Everything starts from a seed string: the same
seed and settings are meant to give the same content every time (see
"Determinism" in the [README](README.md) for the conditions and for what
is checked).

## Install

```toml
[dependencies]
planet_generator = "0.0.8-pre-alpha"
```

The published 0.0.8-pre-alpha doesn't pin the color parser and the
decompressor of SVG maps yet (see "Determinism" in the README).

The public API is exposed through the prelude:

```rust
use planet_generator::prelude::*;
```

## The pipeline

Generation works in layers, each one feeding the next. The typical
entry point when you want control over each step:

```rust
use std::rc::Rc;

// 1. Describe what you want.
let settings = GenerationSettings {
    seed: Rc::from("my universe"),
    ..Default::default()
};

// 2. Check the settings are usable.
settings.validate().expect("Invalid settings");

// 3. Generate, layer by layer.
let mut diagnostics = Diagnostics::default();
let universe = Universe::generate(&settings, &mut diagnostics);
let neighborhood = GalacticNeighborhood::generate(universe, &settings, &mut diagnostics);
let mut galaxy = Galaxy::generate(neighborhood, 0, &settings);

// 4. Pick a spot, in parsecs from the galaxy's center.
let coord = SpaceCoordinates::new(0, 0, 0);
let hex = galaxy.get_hex(coord)?.clone(); // generating the hex also generates its star systems
```

Hexes and divisions are generated lazily and cached on the galaxy, so
`get_hex` and `get_division_at_level` take `&mut self` — the first call
at a coordinate does the work, the next ones are lookups.

To generate a single system yourself:

```rust
let sub_sector = galaxy.get_division_at_level(coord, 1)?.clone();
let system = StarSystem::generate(0, coord, &hex, &sub_sector, &mut galaxy)?;
println!("{}", system.name);
```

## One-shot generation

If you just want everything at once:

```rust
let universe = Generator::generate(settings)?;
for galaxy in &universe.galaxies {
    println!("{}", galaxy);
}
```

`Generator::generate` validates the settings for you and returns
`Err(GenerationError::InvalidSettings(..))` listing every problem found.

## Settings

`GenerationSettings` is one struct with a section per layer. The knobs
you'll reach for most:

```rust
let settings = GenerationSettings {
    seed: Rc::from("42"),
    universe: UniverseSettings {
        use_ours: true,        // our universe's age and era
        fixed_age: None,       // or Some(13.8) to force an age in billions of years
        ..Default::default()
    },
    galaxy: GalaxySettings {
        use_ours: true,        // local group galaxies (Milky Way, Andromeda...)
        fixed_category: None,  // or e.g. Some(GalaxyCategory::Spiral(30000, 1000))
        ..Default::default()
    },
    sector: SectorSettings {
        hex_size: (4, 4, 4),   // parsecs per map hex
        flat_map: true,        // single z level; set hex_size z > 1 for some height
        ..Default::default()
    },
    system: SystemSettings {
        only_interesting: false, // retry systems until one has a Terrestrial or Ocean world
        ..Default::default()
    },
    ..Default::default()
};
```

Ranges are enforced by `validate()`; the docs on each field give the
details. A galaxy is only a bounding box with a shape and a density —
with a small `Irregular` category and your own SVG map (below), it works
just as well to model a single sector.

## Custom maps from SVG

`galactic_map_layers` takes SVG strings describing which region is
where. Paint zones with these exact colors:

| Color | Region | Color | Region |
|---|---|---|---|
| `#FFFFFF` | Core | `#008000` | Ellipse |
| `#FFFF00` | Nucleus | `#800080` | Halo |
| `#FFA500` | Bulge | `#FF00FF` | Aura |
| `#FF0000` | Bar | `#000000` | Void |
| `#0000FF` | Arm | `#808000` | GlobularCluster |
| `#008080` | Disk | `#00FFFF` | OpenCluster |
| `#808080` | Exile | `#000080` | Association |
| `#00FF00` | Stream | | |

Everything unpainted counts as Void (sparse, occasional stray stars).
Regions drive both the density of star systems and their age and
population, so a painted arm behaves like an arm.

Rules of thumb:

- Solid fills only, with the exact colors above. No gradients, no text
  labels. Give the SVG an explicit size or viewBox; it is stretched to
  the galaxy's bounds, with the top edge being the maximum galactic y.
- Write the colors in hex, as in the table. The color parser doesn't know
  every other CSS notation and reads a few as another color, so a zone
  can get the wrong region without a warning in the `diagnostics`
  described below.
- An embedded SVG image that can't be read (damaged compressed data,
  for example) is skipped, and the map shows whatever is painted beneath
  it. The log may mention it, the `diagnostics` don't.
- Pass several layers to give the map height: first layer is the top
  (max z), last is the bottom. With one layer, z is ignored.
- On an axis where the galaxy is one parsec long (`get_galactic_start`
  and `get_galactic_end` are equal there), the middle of the map along
  that axis is used. If that axis is z and there are two layers, the
  second one is used.
- With no layers at all, a built-in default map for the galaxy's
  category is used instead.

A minimal working example ships in the crate as `EXAMPLE_REGION_MAP_SVG`.

## Errors

Fallible calls return `Result<_, GenerationError>`:

```rust
match galaxy.get_hex(coord) {
    Ok(hex) => println!("{} system(s)", hex.contents.len()),
    Err(GenerationError::InvalidCoordinates(c)) => println!("out of bounds: {}", c),
    Err(e) => return Err(e),
}
```

Internal invariants surface as
`GenerationError::InternalInvariant(..)` and configuration problems are
caught by `validate()` with a `SettingsError` per issue.

## Warnings

Some non-fatal problems are collected as warnings instead of stopping
generation, for example on a galaxy:

```rust
for warning in &galaxy.diagnostics.warnings {
    println!("{}", warning);
}
```

Typical cases: an SVG layer that failed to parse (the category's
default map is used instead) and pixels that match no palette color.

## Serialization

The settings and everything generated derive `Serialize`/`Deserialize`,
except the region map and the diagnostics:

```rust
let json = serde_json::to_string(&galaxy)?;
let galaxy_back: Galaxy = serde_json::from_str(&json)?;
```

With `serde_json`, enable the feature that reads finite numbers back
exactly:

```toml
serde_json = { version = "1", features = ["float_roundtrip"] }
```

Without it, some numbers come back slightly different, and a setting that
changed this way can change what is generated after loading.

The region map and the diagnostics are not saved. On a deserialized
galaxy that has map layers, as every generated one does, the first call
of `get_hex`, `get_divisions_for_coord` or `get_division_at_level` with a
valid place and level draws the region map again and clears the
deserialized hex and division caches. They are generated again on demand,
under the conditions given in "Determinism" in the README. The original
warnings are gone after loading. For both reasons, a round-tripped object
can compare unequal to the original.

The map is drawn from the saved SVG layers by the crate versions and
enabled features your application uses when it loads them. If either
differs from what made the save, the galaxy can get other regions and
systems. The library doesn't store the versions and features in the save
and doesn't warn about a difference. Known differences between versions:

- The release of this library after 0.0.8-pre-alpha corrects twenty-one of
  its generation rules, such as the ones for the masses of stars, the
  distances between orbits and the rotation of worlds. The same settings
  give other systems than before.
- `svgtypes` 0.16.2 reads more CSS color notations than the versions
  before it, which painted such a fill black and left such a stroke out.
  Many now paint the intended color, such as `hwb(240 0% 0%)`,
  `hsl(240deg 100% 50%)` and `rgb(0 0 255 / 1)`. Some paint another one:
  `hsl(240deg 100 50)`, without percent signs, gives white instead of
  blue, and `rgb(0% 0 128 / 1)`, with mixed units, gives blue instead of
  navy. Some invalid notations, such as `rgb(0, 0, 255 / 1)`, are painted
  too.
- Before `miniz_oxide` 0.9.1, some damaged compressed images were still
  drawn. 0.9.1 skips them.
- `roxmltree`, which parses the SVG, isn't pinned. Version 0.21.3 rejects
  some files that 0.21.2 read, such as one with two `xmlns` attributes on
  an element. If that file is a layer, the category's default map
  replaces all your layers. If it is an image embedded in a layer, only
  that image is skipped, without a warning in the `diagnostics`. Version
  0.21.3 also reads some entity declarations differently, which can change
  a zone's color.

## Threading

The library is deliberately single-threaded: generated objects use
`Rc<str>` and `RefCell`, so they are `!Send` and `!Sync`. Generate on
one thread; to use the results elsewhere (another thread, a game
engine, an FFI boundary), serialize them and deserialize on the other
side.
