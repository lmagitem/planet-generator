//! How the SVG of a galaxy map is read, where a dependency decides the answer.
//!
//! The color parser and the decompressor behind the map renderer are pinned to
//! exact versions in `Cargo.toml`, because another version can repaint a map
//! and so change the content generated from the same seed. The tests cover
//! examples of the known differences between versions, with a few controls; they
//! don't prove that a new version reads every map alike. When one fails after an
//! update, look for what changed: the pins, the drawn map, its typed warnings or
//! the loading of a saved galaxy.

use planet_generator::prelude::*;
use std::process::Command;
use std::rc::Rc;

/// The other tests use this repository's `Cargo.lock`, which an application
/// doesn't see. An application is only sure to get the same versions if the
/// requirements are exact.
///
/// Cargo runs a test in the folder of its package. `CARGO_MANIFEST_DIR` would be
/// the folder of the build, which can be another copy of this repository if they
/// share a target folder.
#[test]
fn the_color_parser_and_the_decompressor_are_pinned() {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .output()
        .expect("Cargo should start.");
    assert!(output.status.success(), "{output:?}");
    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("Cargo should print JSON.");
    let dependencies = metadata["packages"]
        .as_array()
        .and_then(|packages| {
            packages
                .iter()
                .find(|p| p["name"] == env!("CARGO_PKG_NAME"))
        })
        .and_then(|package| package["dependencies"].as_array())
        .expect("The package should have dependencies.");
    for (name, requirement) in [
        ("svgtypes", "=0.16.2"),
        ("flate2", "=1.1.11"),
        ("miniz_oxide", "=0.9.1"),
    ] {
        // A null kind is a normal dependency, a null target every platform.
        assert!(
            dependencies.iter().any(|d| d["name"] == name
                && d["req"] == requirement
                && d["source"] == "registry+https://github.com/rust-lang/crates.io-index"
                && d["kind"].is_null()
                && d["target"].is_null()
                && d["optional"] == false
                && d["uses_default_features"] == false
                && d["features"].as_array().is_some_and(|f| f.is_empty())),
            "{name} should be pinned to {requirement} from crates.io, without features"
        );
    }
}

/// The compressed drawing used below: an SVG painted entirely Arm (blue).
const VALID: &str = "H4sIAAAAAAACA7MpLktXqMjNySu2VcooKSmw0tcvLy/XKzfWyy9K1zcyMDDQB6pQUijPTCnJsFUyM1FSyEjNTM8oAbPtbIpSk0twSCqkZebk2Col5ZSmKunb2YDMsQMAI3qaN28AAAA=";
/// The same file with one wrong bit in its checksum.
const WRONG_CHECKSUM: &str = "H4sIAAAAAAACA7MpLktXqMjNySu2VcooKSmw0tcvLy/XKzfWyy9K1zcyMDDQB6pQUijPTCnJsFUyM1FSyEjNTM8oAbPtbIpSk0twSCqkZebk2Col5ZSmKunb2YDMsQMAInqaN28AAAA=";

/// The same drawing stored uncompressed, followed by an empty compressed block.
/// The literal and the distance table of that block hold one code each, and
/// `tables` is the base64 character with their lengths. A single code must be one bit long.
/// Checksum and size are correct.
fn with_code_tables(tables: char) -> String {
    format!(
        concat!(
            "H4sIAAAAAAAA/wBvAJD/PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI2NCIg",
            "aGVpZ2h0PSI2NCI+PHJlY3Qgd2lkdGg9IjY0IiBoZWlnaHQ9IjY0IiBmaWxsPSJibHVlIi8+PC9zdmc+",
            "BcABCQAAAICg/68{}I3qaN28AAAA="
        ),
        tables
    )
}

/// Both codes are one bit long, as they must be.
fn valid_tables() -> String {
    with_code_tables('V')
}

/// Two bits for the distance code, then two bits for the end-of-block code.
/// miniz_oxide 0.8 still accepted both files.
fn damaged_tables() -> [String; 2] {
    [with_code_tables('N'), with_code_tables('T')]
}

/// A map layer that embeds the image on top of a rectangle painted Bar (red).
fn layer_with_image(image: &str) -> String {
    format!(
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64">"##,
            r##"<rect width="64" height="64" fill="#FF0000"/>"##,
            r##"<image width="64" height="64" href="data:image/svg+xml;base64,{}"/></svg>"##
        ),
        image
    )
}

/// The region at the center of a map made of this single layer, which must not
/// give a typed warning: every pixel has a color of the palette.
fn region_of(layer: String) -> GalacticRegion {
    let mut diagnostics = Diagnostics::default();
    let map = GalacticRegionMap::build_with_diagnostics(
        &[layer],
        SpaceCoordinates::new(-32, -32, 0),
        SpaceCoordinates::new(32, 32, 0),
        &mut diagnostics,
    )
    .expect("The layer itself should be a valid SVG.");
    assert!(diagnostics.warnings.is_empty(), "{diagnostics:?}");
    map.region_at(SpaceCoordinates::new(0, 0, 0))
}

#[test]
fn damaged_embedded_images_are_skipped() {
    for valid in [VALID, &valid_tables()] {
        assert_eq!(region_of(layer_with_image(valid)), GalacticRegion::Arm);
    }
    let [distance_table, literal_table] = damaged_tables();
    for damaged in [WRONG_CHECKSUM, &distance_table, &literal_table] {
        assert_eq!(
            region_of(layer_with_image(damaged)),
            GalacticRegion::Bar,
            "The zone beneath a damaged image should show: {damaged}"
        );
    }
}

/// A map layer painted Bar (red) with a second rectangle on top.
fn layer_with_rectangle(attributes: &str) -> String {
    format!(
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64">"##,
            r##"<rect width="64" height="64" fill="#FF0000"/>"##,
            r##"<rect width="64" height="64" {}/></svg>"##
        ),
        attributes
    )
}

#[test]
fn color_notations_are_read_as_documented() {
    let painted = |color: &str| region_of(layer_with_rectangle(&format!(r#"fill="{color}""#)));
    for blue in ["#0000FF", "blue", "rgb(0, 0, 255)"] {
        assert_eq!(painted(blue), GalacticRegion::Arm, "{blue}");
    }
    // Painted black before svgtypes 0.16.2.
    for blue in ["rgb(0 0 255 / 1)", "hsl(240deg 100% 50%)", "hwb(240 0% 0%)"] {
        assert_eq!(painted(blue), GalacticRegion::Arm, "{blue}");
    }
    // The pinned parser doesn't know this notation of blue, and the renderer
    // then paints the shape black.
    assert_eq!(painted("color(srgb 0 0 1)"), GalacticRegion::Void);
    // The pinned parser misreads these: CSS means blue and navy, it paints
    // white and blue. A version that corrects them changes existing maps.
    assert_eq!(painted("hsl(240deg 100 50)"), GalacticRegion::Core);
    assert_eq!(painted("rgb(0% 0 128 / 1)"), GalacticRegion::Arm);
}

#[test]
fn an_invalid_transform_origin_is_ignored() {
    // Turned by 180 degrees around the default origin, a corner, the blue
    // rectangle moves onto the map. Around the map's center it stays outside.
    let turned = |origin: &str| {
        region_of(layer_with_rectangle(&format!(
            r##"x="-64" y="-64" fill="#0000FF" transform="rotate(180)" {origin}"##
        )))
    };
    assert_eq!(turned(r#"transform-origin="32 32""#), GalacticRegion::Bar);
    assert_eq!(turned(""), GalacticRegion::Arm);
    // svgtypes 0.16.1 panicked on this one.
    assert_eq!(turned(r#"transform-origin="-""#), GalacticRegion::Arm);
}

/// The region and the number of systems at a place that is empty in an Arm but
/// has a system in a Bar.
fn sample(galaxy: &mut Galaxy) -> (GalacticRegion, usize) {
    let place = SpaceCoordinates::new(4, 0, 0);
    let systems = galaxy
        .get_hex(place)
        .expect("The place should be inside the galaxy.")
        .contents
        .len();
    let divisions = galaxy
        .get_divisions_for_coord(place)
        .expect("The place should be inside the galaxy.");
    // One division per level, 0 to 9. These maps have one color, so all agree.
    assert!(divisions.iter().map(|division| division.level).eq(0..=9));
    let region = divisions[0].region;
    assert!(divisions.iter().all(|division| division.region == region));
    (region, systems)
}

fn save_and_load(galaxy: &Galaxy) -> Galaxy {
    let json = serde_json::to_string(galaxy).expect("The galaxy should serialize.");
    serde_json::from_str(&json).expect("The galaxy should deserialize.")
}

#[test]
fn a_loaded_galaxy_reads_its_saved_layers_again() {
    let settings = GenerationSettings {
        seed: Rc::from("4629"),
        galaxy: GalaxySettings {
            fixed_neighborhood: Some(GalacticNeighborhoodDensity::Group(1, 0)),
            fixed_category: Some(GalaxyCategory::Irregular(600, 600, 200)),
            galactic_map_layers: vec![layer_with_image(&valid_tables())],
            ..Default::default()
        },
        ..Default::default()
    };
    let mut galaxy = Generator::generate(settings)
        .expect("The settings should be valid.")
        .galaxies
        .remove(0);
    let before = sample(&mut galaxy);
    assert_eq!(before, (GalacticRegion::Arm, 0));
    assert_eq!(sample(&mut save_and_load(&galaxy)), before);

    // Stands for a save made while the damaged image was still drawn: it holds
    // the empty place, but the first query redraws the map without the image.
    for damaged in damaged_tables() {
        galaxy.galactic_map_layers = vec![layer_with_image(&damaged)];
        let mut loaded = save_and_load(&galaxy);
        assert!(!loaded.hexes.is_empty() && !loaded.divisions.is_empty());
        assert_eq!(sample(&mut loaded), (GalacticRegion::Bar, 1));

        // The same when the first query asks for a division instead of a hex.
        let mut loaded = save_and_load(&galaxy);
        let division = loaded
            .get_division_at_level(SpaceCoordinates::new(4, 0, 0), 1)
            .expect("The place should be inside the galaxy.");
        assert_eq!(division.region, GalacticRegion::Bar);
        assert_eq!(sample(&mut loaded), (GalacticRegion::Bar, 1));
    }
}
