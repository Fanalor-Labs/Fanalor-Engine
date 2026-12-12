//! Every input map the engine ships — its own, each sample game's and the
//! 3D template's — reads, and drives its touch bindings of 0.5.0's kinds
//! (a named zone's stick or button) exactly as 0.5.0's rule did: a finger
//! drives a zone it went down in (stage 86). Stage 170a gave a finger to
//! the smallest bound zone it went down in; no shipped map nests one of
//! those zones in another, so none may read differently. Courtyard's tag
//! button (an `Area`) sits inside its look's drag (stage 171): neither
//! kind was 0.5.0's, and its own tests pin both by what they do
//! (`games/courtyard/tests/touch.rs`).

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
        root.join("crates/xtask/template/3d/default.input.ron.tpl"),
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

#[test]
fn the_engine_s_stick_walks_up_and_down_too() {
    let path = workspace().join("assets/default.input.ron");
    let map =
        ActionMap::from_ron(&std::fs::read_to_string(&path).expect("reads"), &path).expect("loads");
    let mut input = Input::new();
    input.set_screen(SCREEN);
    // A thumb down in the bottom-left, slid up a whole radius: a ladder
    // climbed on a phone.
    input.on_touch(1, TouchPhase::Started, Vec2::new(200.0, 500.0));
    input.on_touch(1, TouchPhase::Moved, Vec2::new(200.0, 450.0));
    input.update_actions(&map);
    assert_eq!(input.action_axis("move_down", "move_up"), 1.0);
    assert_eq!(input.action_axis("move_left", "move_right"), 0.0);
    input.on_touch(1, TouchPhase::Moved, Vec2::new(200.0, 550.0));
    input.update_actions(&map);
    assert_eq!(input.action_axis("move_down", "move_up"), -1.0);
}
