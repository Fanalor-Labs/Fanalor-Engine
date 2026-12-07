//! The courtyard's in-house assets and the generator that writes them: the
//! level, the crate and the door as glTF, the sky, Mira's sprite, the
//! skinned character, the sounds, and the scene that puts them together
//! (`layout.rs` says where everything is).
//!
//! `regenerate_the_courtyard` writes them all into `games/courtyard/assets`
//! and is `#[ignore]`d — a test run must not rewrite the working tree:
//! `cargo test -p courtyard --test assets -- --ignored`. The other tests
//! check that what is shipped is what the generator writes, byte for byte
//! — the scene too, its ids made from its entities' paths
//! (`scene/ids.rs`): a scene edited in the editor and saved is caught
//! here, and goes back into the generator.

mod character;
mod layout;
mod level;
mod mesh;
mod pictures;
mod props;
mod scene;
mod sounds;

use std::path::{Path, PathBuf};

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

/// The level, the props, the sky and Mira: their paths, and their bytes.
fn geometry() -> Vec<(String, Vec<u8>)> {
    vec![
        ("models/level.glb".to_owned(), level::glb()),
        ("models/crate.glb".to_owned(), props::crate_glb()),
        ("models/door.glb".to_owned(), props::door_glb()),
        ("skies/courtyard.hdr".to_owned(), pictures::sky_hdr(64, 32)),
        ("sprites/mira.png".to_owned(), pictures::mira_png()),
    ]
}

/// Every generated file but the scene: its path, and its bytes.
fn generated() -> Vec<(String, Vec<u8>)> {
    let mut files = geometry();
    files.extend(character::files());
    files.extend(sounds::files());
    files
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
    std::fs::write(root.join(SCENE), scene::scene(&root)).expect("the scene is written");
}

/// The scene, under the asset root.
const SCENE: &str = "scenes/main.ron";

#[test]
fn the_shipped_scene_is_what_the_generator_writes() {
    let shipped = std::fs::read_to_string(assets().join(SCENE))
        .unwrap_or_else(|e| panic!("{SCENE}: {e}; run regenerate_the_courtyard"));
    let generated = scene::scene(&assets());
    assert!(
        shipped == generated,
        "{SCENE} differs: run regenerate_the_courtyard"
    );
    assert_eq!(generated, scene::scene(&assets()), "the same every time");
}

#[test]
fn the_shipped_assets_are_what_the_generator_writes() {
    for (path, bytes) in generated() {
        let shipped = std::fs::read(assets().join(&path))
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
    for (path, bytes) in generated() {
        assert!(bytes.len() < 96 * 1024, "{path}: {} bytes", bytes.len());
    }
    let total: usize = geometry().iter().map(|(_, bytes)| bytes.len()).sum();
    assert!(total < 96 * 1024, "the geometry: {total} bytes");
}

#[test]
fn every_solid_is_a_box_with_room_inside() {
    for (min, max) in level::solids() {
        for k in 0..3 {
            assert!(max[k] > min[k], "{min:?}..{max:?}");
        }
    }
}
