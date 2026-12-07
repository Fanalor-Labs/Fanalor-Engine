//! The courtyard's in-house assets and the generator that writes them: the
//! level, the crate and the door as glTF, the sky, Mira's sprite, and the
//! scene that puts them together (`layout.rs` says where everything is).
//!
//! `regenerate_the_courtyard` writes them all into `games/courtyard/assets`
//! and is `#[ignore]`d — a test run must not rewrite the working tree:
//! `cargo test -p courtyard --test assets -- --ignored`. The other tests
//! check that what is shipped is what the generator writes, byte for byte
//! (the scene is not compared: its ids are new each time, and the editor
//! may have changed it since).

mod layout;
mod level;
mod mesh;
mod pictures;
mod props;
mod scene;

use std::path::{Path, PathBuf};

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

/// Every generated file but the scene: its path, and its bytes.
fn generated() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("models/level.glb", level::glb()),
        ("models/crate.glb", props::crate_glb()),
        ("models/door.glb", props::door_glb()),
        ("skies/courtyard.hdr", pictures::sky_hdr(64, 32)),
        ("sprites/mira.png", pictures::mira_png()),
    ]
}

#[test]
#[ignore = "writes into the working tree; run with --ignored to regenerate"]
fn regenerate_the_courtyard() {
    let root = assets();
    for (path, bytes) in generated() {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("the folder");
        std::fs::write(&file, bytes).expect("written");
    }
    let scene = scene::scene(&root);
    std::fs::write(root.join("scenes/main.ron"), scene).expect("the scene is written");
}

#[test]
fn the_shipped_assets_are_what_the_generator_writes() {
    for (path, bytes) in generated() {
        let shipped = std::fs::read(assets().join(path))
            .unwrap_or_else(|e| panic!("{path}: {e}; run regenerate_the_courtyard"));
        assert!(
            shipped == bytes,
            "{path} differs: run regenerate_the_courtyard"
        );
    }
}

#[test]
fn the_shipped_assets_stay_small() {
    // The repository, the web build and CI all carry them.
    let total: usize = generated().iter().map(|(_, bytes)| bytes.len()).sum();
    assert!(total < 96 * 1024, "{total} bytes");
}

#[test]
fn every_solid_is_a_box_with_room_inside() {
    for (min, max) in level::solids() {
        for k in 0..3 {
            assert!(max[k] > min[k], "{min:?}..{max:?}");
        }
    }
}
