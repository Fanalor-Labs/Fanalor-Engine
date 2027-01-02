//! The courtyard's in-house assets and the generator that writes them: the
//! level, the crate, the door and the torch as glTF, the ground's pictures,
//! the sky, Mira's sprite, a footprint, the skinned character, the sounds, and the scene that puts them together
//! (`layout.rs` says where everything is).
//!
//! `regenerate_the_courtyard` writes them all into `games/courtyard/assets`
//! and is `#[ignore]`d — a test run must not rewrite the working tree:
//! `cargo test -p courtyard --test assets -- --ignored`. The other tests
//! check that what is shipped is what the generator writes, byte for byte
//! — the scene and the player prefab too, their ids made from their
//! entities' paths
//! (`scene/ids.rs`): a scene edited in the editor and saved is caught
//! here, and goes back into the generator.

mod character;
mod colliders;
mod ground;
mod layout;
mod level;
mod mesh;
mod noise;
mod pictures;
mod props;
mod scene;
mod sounds;
mod tower;

use std::path::{Path, PathBuf};

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

/// The level, the props, the sky, Mira and a footprint: their paths, and
/// their bytes.
fn geometry() -> Vec<(String, Vec<u8>)> {
    vec![
        ("models/level.glb".to_owned(), level::glb()),
        ("models/crate.glb".to_owned(), props::crate_glb()),
        ("models/door.glb".to_owned(), props::door_glb()),
        ("models/torch.glb".to_owned(), props::torch_glb()),
        ("skies/courtyard.hdr".to_owned(), pictures::sky_hdr(64, 32)),
        ("sprites/mira.png".to_owned(), pictures::mira_png()),
        (
            "textures/footprint.png".to_owned(),
            pictures::footprint_png(),
        ),
    ]
}

/// Every generated file but the scene: its path, and its bytes.
fn generated() -> Vec<(String, Vec<u8>)> {
    let mut files = geometry();
    files.extend(character::files());
    files.extend(ground::files());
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
    for (path, text) in scene::files(&root) {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("the folder");
        std::fs::write(&file, text).expect("written");
    }
}

#[test]
fn the_shipped_scene_and_player_are_what_the_generator_writes() {
    let generated = scene::files(&assets());
    for (path, text) in &generated {
        let shipped = std::fs::read_to_string(assets().join(path))
            .unwrap_or_else(|e| panic!("{path}: {e}; run regenerate_the_courtyard"));
        assert!(
            &shipped == text,
            "{path} differs: run regenerate_the_courtyard"
        );
    }
    assert_eq!(generated, scene::files(&assets()), "the same every time");
    assert!(generated.iter().any(|(path, _)| path == scene::SCENE));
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

#[test]
fn every_flight_is_walkable_and_meets_its_landings() {
    let walkable = 45f32.to_radians();
    let flights = tower::flights();
    assert_eq!(flights.len(), layout::FLIGHTS);
    for (i, flight) in flights.iter().enumerate() {
        assert!(flight.angle().abs() < walkable * 0.8, "{flight:?}");
        assert_eq!(flight.from[1], layout::FLIGHT_RISE * i as f32);
        assert_eq!(flight.to[1], flight.from[1] + layout::FLIGHT_RISE);
        // Its top's ends are where it was asked to run.
        let [cx, cy, _] = flight.centre();
        let [h, t, _] = flight.half_extents();
        let a = flight.angle();
        // Along the slab half its length, up through it half its thickness.
        let top = |s: f32| {
            [
                cx + s * h * a.cos() - t * a.sin(),
                cy + s * h * a.sin() + t * a.cos(),
            ]
        };
        let ends = [top(-1.0), top(1.0)];
        for end in [flight.from, flight.to] {
            assert!(
                ends.iter()
                    .any(|e| (e[0] - end[0]).abs() < 1e-4 && (e[1] - end[1]).abs() < 1e-4),
                "{flight:?}: {ends:?}"
            );
        }
    }
}

#[test]
fn the_tower_s_top_floor_is_out_of_interest_of_the_yard_below() {
    // Two capsules at the same height above their floors: the one on top
    // is the tower's height above the one below, wherever both stand. A
    // client keeps an entity until it is past the interest's leaving
    // distance (the radius and its hysteresis).
    let interest = courtyard::replication_config()
        .interest
        .expect("the courtyard sends by interest");
    assert_eq!(interest.radius, courtyard::INTEREST_RADIUS);
    let leaves = interest.leave_radius(interest.radius);
    assert!(
        layout::tower_top() > leaves + 0.5,
        "{} m up, left at {leaves} m",
        layout::tower_top()
    );
    // And the gem up there is on the top floor.
    let [x, y, z] = layout::GEMS[1];
    assert!(y > layout::tower_top() && y < layout::tower_top() + 1.0);
    assert!(x > layout::TOWER_X[0] && x < layout::TOWER_X[1]);
    assert!(z > layout::TOWER_LANES[1][0] && z < layout::TOWER_LANES[1][1]);
}

#[test]
fn the_first_spawn_point_is_where_the_camera_is_placed_behind() {
    assert_eq!(
        courtyard::SPAWN_POINTS[0],
        fanalor_render::glam::Vec3::from(layout::START)
    );
}

#[test]
fn the_ground_is_drawn_by_its_layers_in_squares_a_few_decals_fill() {
    let (_, scene) = scene::files(&assets()).remove(0);
    let material = format!("material:Some(Path({:?}))", "materials/ground.material.ron");
    // The yard's four by four, and the garden's row behind it.
    assert_eq!(scene.matches(&material).count(), 20);
}
