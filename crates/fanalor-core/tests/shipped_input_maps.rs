//! Every input map the engine ships — its own, each sample game's and the
//! 3D template's — reads, and drives its touch bindings of 0.5.0's kinds
//! (a named zone's stick or button) exactly as 0.5.0's rule did: a finger
//! drives a zone it went down in (stage 86). Stage 170a gave a finger to
//! the smallest bound zone it went down in; no shipped map nests one of
//! those zones in another, so none may read differently. Two shipped
//! buttons are `Area`s inside their look's drag — the 3D template's jump
//! (stage 170b) and courtyard's tag (stage 171): neither kind was 0.5.0's,
//! and they are pinned by what they do — the template's below, courtyard's
//! in its own tests (`games/courtyard/tests/touch.rs`).

use std::path::{Path, PathBuf};

use fanalor_core::input::{TouchDir, TouchPhase, TouchZone};
use fanalor_core::{ActionMap, Binding, Input};
use fanalor_render::glam::Vec2;

const SCREEN: Vec2 = Vec2::new(1200.0, 600.0);
/// A twelfth of the shorter side: the stick's radius.
const RADIUS: f32 = 50.0;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every shipped map, by its path in the workspace.
fn shipped() -> Vec<PathBuf> {
    let root = workspace();
    let mut maps = vec![
        root.join("assets/default.input.ron"),
        root.join("crates/fanalor-build/template/3d/default.input.ron.tpl"),
    ];
    let games = std::fs::read_dir(root.join("games")).expect("the games folder");
    for game in games {
        let assets = game.expect("a game").path().join("assets");
        let Ok(files) = std::fs::read_dir(&assets) else {
            continue;
        };
        for file in files {
            let path = file.expect("a file").path();
            if path.to_string_lossy().ends_with(".input.ron") {
                maps.push(path);
            }
        }
    }
    maps.sort();
    maps
}

/// 0.5.0's zones, as stage 86 wrote them.
fn contained_before(zone: TouchZone, point: Vec2) -> bool {
    let (left, bottom) = (point.x < SCREEN.x * 0.5, point.y >= SCREEN.y * 0.5);
    match zone {
        TouchZone::Anywhere => true,
        TouchZone::LeftHalf => left,
        TouchZone::RightHalf => !left,
        TouchZone::BottomLeft => left && bottom,
        TouchZone::BottomRight => !left && bottom,
        TouchZone::Area { .. } => panic!("0.5.0 had no areas: {zone:?}"),
    }
}

#[test]
fn every_shipped_map_drives_its_touch_bindings_as_before() {
    let maps = shipped();
    assert!(maps.len() >= 6, "{maps:?}");
    let slides = [
        Vec2::ZERO,
        Vec2::new(RADIUS, 0.0),
        Vec2::new(-RADIUS * 0.5, 0.0),
        Vec2::new(0.0, -RADIUS),
        Vec2::new(0.0, RADIUS * 0.75),
    ];
    for path in maps {
        let text = std::fs::read_to_string(&path).expect("reads");
        let map = ActionMap::from_ron(&text, &path).expect("a shipped map loads");
        // 0.5.0's kinds: an area or a drag is not one.
        let touch: Vec<Binding> = map
            .names()
            .flat_map(|name| map.bindings(name).iter().copied())
            .filter(|binding| {
                matches!(binding, Binding::Touch(zone, _) if !matches!(zone, TouchZone::Area { .. }))
            })
            .collect();
        for x in (0..=12).map(|i| i as f32 * 100.0 - 1.0) {
            for y in (0..=6).map(|i| i as f32 * 100.0 - 1.0) {
                let start = Vec2::new(x, y);
                for slide in slides {
                    let mut input = Input::new();
                    input.set_screen(SCREEN);
                    input.on_touch(1, TouchPhase::Started, start);
                    input.on_touch(1, TouchPhase::Moved, start + slide);
                    input.set_frame_seconds(1.0 / 60.0);
                    input.update_actions(&map);
                    for binding in &touch {
                        let Binding::Touch(zone, dir) = *binding else {
                            unreachable!("only touches were kept: {binding:?}");
                        };
                        let before = if contained_before(zone, start) {
                            dir.amount(slide, RADIUS)
                        } else {
                            0.0
                        };
                        assert_eq!(
                            input.binding_value(*binding),
                            before,
                            "{} {binding} from {start} by {slide}",
                            path.display()
                        );
                        let pressed = dir == TouchDir::Hold && contained_before(zone, start);
                        assert_eq!(
                            input.was_binding_pressed(*binding),
                            pressed,
                            "{} {binding} from {start}",
                            path.display()
                        );
                    }
                }
            }
        }
    }
}

fn read_map(path: &str) -> ActionMap {
    let path = workspace().join(path);
    ActionMap::from_ron(&std::fs::read_to_string(&path).expect("reads"), &path).expect("loads")
}

#[test]
fn the_stick_walks_up_and_down_too() {
    // The engine's (a ladder climbed on a phone), the 3D template's
    // (forward and back) and arena's (seen from above, stage 170b).
    for path in [
        "assets/default.input.ron",
        "crates/fanalor-build/template/3d/default.input.ron.tpl",
        "games/arena/assets/default.input.ron",
    ] {
        let map = read_map(path);
        let mut input = Input::new();
        input.set_screen(SCREEN);
        // A thumb down in the bottom-left, slid up a whole radius.
        input.on_touch(1, TouchPhase::Started, Vec2::new(200.0, 500.0));
        input.on_touch(1, TouchPhase::Moved, Vec2::new(200.0, 450.0));
        input.update_actions(&map);
        assert_eq!(input.action_axis("move_down", "move_up"), 1.0, "{path}");
        assert_eq!(input.action_axis("move_left", "move_right"), 0.0, "{path}");
        input.on_touch(1, TouchPhase::Moved, Vec2::new(200.0, 550.0));
        input.update_actions(&map);
        assert_eq!(input.action_axis("move_down", "move_up"), -1.0, "{path}");
    }
}

#[test]
fn the_3d_template_looks_by_a_drag_and_jumps_by_a_button_inside_it() {
    let map = read_map("crates/fanalor-build/template/3d/default.input.ron.tpl");
    let looks = |input: &Input| {
        (
            input.action_axis("look_left", "look_right"),
            input.action_axis("look_down", "look_up"),
        )
    };
    // A +100 px drag on the right half, above the button, in a 1/60 s
    // frame: a sixth of the 600 px side, 10 a second; no jump.
    let mut input = Input::new();
    input.set_screen(SCREEN);
    input.set_frame_seconds(1.0 / 60.0);
    input.on_touch(1, TouchPhase::Started, Vec2::new(700.0, 200.0));
    input.on_touch(1, TouchPhase::Moved, Vec2::new(800.0, 200.0));
    input.update_actions(&map);
    let (yaw, pitch) = looks(&input);
    assert!((yaw - 10.0).abs() < 1e-4, "{yaw}");
    assert_eq!(pitch, 0.0);
    assert!(!input.action("jump").is_held());

    // A finger on the button — 900..1140 × 330..540 px — jumps, and slid
    // 100 px looks nowhere.
    let mut input = Input::new();
    input.set_screen(SCREEN);
    input.set_frame_seconds(1.0 / 60.0);
    input.on_touch(1, TouchPhase::Started, Vec2::new(1000.0, 400.0));
    input.on_touch(1, TouchPhase::Moved, Vec2::new(1100.0, 300.0));
    input.update_actions(&map);
    assert!(input.action("jump").pressed());
    assert_eq!(looks(&input), (0.0, 0.0));
    // Beside it, in the bottom-right but off the button: a look, no jump.
    let mut input = Input::new();
    input.set_screen(SCREEN);
    input.set_frame_seconds(1.0 / 60.0);
    input.on_touch(1, TouchPhase::Started, Vec2::new(700.0, 500.0));
    input.on_touch(1, TouchPhase::Moved, Vec2::new(700.0, 440.0));
    input.update_actions(&map);
    assert!(!input.action("jump").is_held());
    let (yaw, pitch) = looks(&input);
    assert_eq!(yaw, 0.0);
    assert!((pitch - 6.0).abs() < 1e-4, "{pitch}");
}
