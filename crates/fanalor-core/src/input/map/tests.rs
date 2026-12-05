use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use super::*;

const FILE: &str = r#"(
    version: 1,
    actions: {
        "jump": (bindings: [Key(Space), Key(ArrowUp)]),
        "fire": (bindings: [Mouse(Left)]),
    },
)"#;

fn parsed() -> ActionMap {
    ActionMap::from_ron(FILE, Path::new("test.input.ron")).expect("parses")
}

#[test]
fn a_file_names_its_actions_and_their_bindings() {
    let map = parsed();
    assert_eq!(
        map.bindings("jump"),
        &[Binding::Key(KeyCode::Space), Binding::Key(KeyCode::ArrowUp)]
    );
    assert_eq!(map.bindings("fire"), &[Binding::Mouse(MouseButton::Left)]);
    assert!(map.bindings("nothing").is_empty());
}

#[test]
fn a_map_round_trips_through_ron() {
    let map = parsed();
    let text = map.to_ron().expect("writes");
    assert_eq!(
        ActionMap::from_ron(&text, Path::new("again")).expect("reads"),
        map
    );
}

#[test]
fn pad_bindings_and_a_dead_zone_read_from_a_file() {
    use crate::input::binding::{Direction, PadAxis, PadButton};
    let text = r#"(version: 1, actions: {
        "jump": (bindings: [Pad(South)]),
        "left": (bindings: [PadAxis(LeftStickX, Negative)], deadzone: 0.4),
    })"#;
    let map = ActionMap::from_ron(text, Path::new("x")).expect("parses");
    assert_eq!(map.bindings("jump"), &[Binding::Pad(PadButton::South)]);
    assert_eq!(
        map.bindings("left"),
        &[Binding::PadAxis(PadAxis::LeftStickX, Direction::Negative)]
    );
    assert_eq!(map.deadzone("left"), 0.4);
    assert_eq!(map.deadzone("jump"), DEFAULT_DEADZONE);
}

#[test]
fn a_dead_zone_out_of_range_is_clamped() {
    let mut map = ActionMap::new();
    map.set_deadzone("a", 3.0);
    map.set_deadzone("b", f32::NAN);
    assert_eq!(map.deadzone("a"), MAX_DEADZONE);
    assert_eq!(map.deadzone("b"), DEFAULT_DEADZONE);
}

#[test]
fn another_version_is_refused() {
    let text = FILE.replace("version: 1", "version: 9");
    assert!(matches!(
        ActionMap::from_ron(&text, Path::new("x")),
        Err(MapError::UnsupportedVersion { found: 9, .. })
    ));
}

#[test]
fn an_empty_action_name_is_refused() {
    let text = r#"(version: 1, actions: { " ": (bindings: []) })"#;
    assert!(matches!(
        ActionMap::from_ron(text, Path::new("x")),
        Err(MapError::EmptyActionName { .. })
    ));
}

#[test]
fn rebinding_takes_the_control_off_every_other_action() {
    let mut map = parsed();
    map.rebind("fire", 0, Binding::Key(KeyCode::Space));

    assert_eq!(map.bindings("fire"), &[Binding::Key(KeyCode::Space)]);
    assert_eq!(map.bindings("jump"), &[Binding::Key(KeyCode::ArrowUp)]);
}

#[test]
fn rebinding_past_the_last_slot_appends() {
    let mut map = parsed();
    map.rebind("jump", 5, Binding::Key(KeyCode::KeyW));
    assert_eq!(map.bindings("jump").len(), 3);
}

#[test]
fn bind_does_not_duplicate_and_unbind_reports() {
    let mut map = ActionMap::new();
    map.bind("jump", Binding::Key(KeyCode::Space));
    map.bind("jump", Binding::Key(KeyCode::Space));
    assert_eq!(map.bindings("jump").len(), 1);
    assert!(map.unbind("jump", Binding::Key(KeyCode::Space)));
    assert!(!map.unbind("jump", Binding::Key(KeyCode::Space)));
}

#[test]
fn save_writes_a_file_load_reads_back() {
    let dir = fanalor_testkit::scratch_root();
    let path = dir.join("settings").join("player.input.ron");
    let map = parsed();
    map.save(&path).expect("saves");
    assert_eq!(ActionMap::load(&path).expect("loads"), map);
    assert!(
        !path.with_extension("ron.tmp").exists(),
        "no temporary left"
    );
}

#[test]
fn a_mouse_axis_reads_from_a_file_and_a_bad_scale_is_refused() {
    use crate::input::binding::Direction;
    use crate::input::MouseAxis;
    let text = r#"(version: 1, actions: {
        "look_up": (bindings: [MouseMotion(axis: Y, direction: Positive, scale: 0.002)]),
    })"#;
    let map = ActionMap::from_ron(text, Path::new("x")).expect("parses");
    assert_eq!(
        map.bindings("look_up"),
        &[Binding::MouseMotion {
            axis: MouseAxis::Y,
            direction: Direction::Positive,
            scale: 0.002,
        }]
    );
    let again = ActionMap::from_ron(&map.to_ron().expect("writes"), Path::new("y"));
    assert_eq!(again.expect("reads back"), map, "the scale to the bit");
    for scale in ["0.0", "-0.5", "inf", "NaN"] {
        let text = text.replace("0.002", scale);
        let refused = ActionMap::from_ron(&text, Path::new("x"));
        assert!(
            matches!(
                refused,
                Err(MapError::BadMotionScale { ref action, .. }) if action == "look_up"
            ),
            "scale {scale}"
        );
        let said = refused.expect_err("refused").to_string();
        assert!(said.contains(&format!("scale {scale}")), "{said}");
    }
}
