use super::*;

#[test]
fn the_3d_input_map_is_the_engine_s_with_look_actions() {
    use fanalor_core::input::{TouchDir, TouchZone};
    use fanalor_core::{ActionMap, Binding, Direction, MouseAxis, PadAxis};

    // The jump button: low in the right half, inside the look's drag.
    const BUTTON: TouchZone = TouchZone::Area {
        left: 75,
        top: 55,
        width: 20,
        height: 35,
    };

    let engine_path = workspace().join("assets/default.input.ron");
    let engine = ActionMap::from_ron(
        &read(&workspace(), "assets/default.input.ron"),
        &engine_path,
    )
    .expect("the engine's map reads");
    let root = scratch_workspace();
    let names = Names::new("deep", None).expect("a name");
    let dir = create(&root, &names, Dimension::D3, &Taken::always()).expect("made");
    let path = dir.join("assets/default.input.ron");
    let deep = ActionMap::from_ron(&read(&dir, "assets/default.input.ron"), &path)
        .expect("the 3D map reads");

    // Every action of the engine's, bound alike — but jump, which W and Up
    // do not press in 3D (they walk forward), and whose finger is a button
    // in the corner of the look's half, not the whole bottom-right.
    for name in engine.names() {
        assert!(deep.contains(name), "the 3D map has {name}");
        let expected: Vec<Binding> = engine
            .bindings(name)
            .iter()
            .copied()
            .filter(|binding| {
                name != "jump"
                    || !matches!(
                        binding,
                        Binding::Key(fanalor_core::KeyCode::KeyW | fanalor_core::KeyCode::ArrowUp)
                    )
            })
            .map(|binding| match binding {
                Binding::Touch(TouchZone::BottomRight, TouchDir::Hold) if name == "jump" => {
                    Binding::Touch(BUTTON, TouchDir::Hold)
                }
                other => other,
            })
            .collect();
        assert_eq!(deep.bindings(name), expected.as_slice(), "{name}");
    }

    // And four looks on the right stick and a finger's drag on the right
    // half, which the camera's rig names, and four on the mouse's motion,
    // which the game reads while the cursor is held — up being up for all.
    let mut looks: Vec<&str> = deep.names().filter(|name| !engine.contains(name)).collect();
    looks.sort_unstable();
    assert_eq!(
        looks,
        [
            "look_down",
            "look_left",
            "look_right",
            "look_up",
            "mouse_look_down",
            "mouse_look_left",
            "mouse_look_right",
            "mouse_look_up",
        ]
    );
    for (way, stick, mouse, direction) in [
        (
            "left",
            PadAxis::RightStickX,
            MouseAxis::X,
            Direction::Negative,
        ),
        (
            "right",
            PadAxis::RightStickX,
            MouseAxis::X,
            Direction::Positive,
        ),
        (
            "down",
            PadAxis::RightStickY,
            MouseAxis::Y,
            Direction::Negative,
        ),
        (
            "up",
            PadAxis::RightStickY,
            MouseAxis::Y,
            Direction::Positive,
        ),
    ] {
        let look = format!("look_{way}");
        assert_eq!(
            deep.bindings(&look),
            [
                Binding::PadAxis(stick, direction),
                Binding::TouchDrag {
                    zone: TouchZone::RightHalf,
                    axis: mouse,
                    direction,
                    scale: 1.0,
                },
            ],
            "{look}"
        );
        let mouse_look = format!("mouse_look_{way}");
        let bindings = deep.bindings(&mouse_look);
        assert!(
            matches!(
                bindings,
                [Binding::MouseMotion { axis, direction: towards, scale }]
                    if *axis == mouse && *towards == direction && *scale == 0.002
            ),
            "{mouse_look}: {bindings:?}"
        );
    }
}

#[test]
fn a_3d_game_draws_bodies_between_steps_and_opens_in_the_3d_view() {
    /// `editor.ron` as the editor reads it (`fanalor-editor`'s
    /// `EditorSettings`), refusing anything else.
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct EditorFile {
        version: u32,
        default_view: View,
    }
    #[derive(Debug, PartialEq, serde::Deserialize)]
    enum View {
        D2,
        D3,
    }

    let root = scratch_workspace();
    let names = Names::new("deep", None).expect("a name");
    let dir = create(&root, &names, Dimension::D3, &Taken::always()).expect("made");
    let render = fanalor_core::parse_render_settings(&read(&dir, "assets/default.render.ron"))
        .expect("the engine reads the render settings");
    assert!(render.physics_interpolation);
    let editor: EditorFile = ron::from_str(&read(&dir, "editor.ron")).expect("editor.ron");
    assert_eq!((editor.version, editor.default_view), (1, View::D3));

    // The scene: what the spec's checklist names, the listener on the
    // camera, a sun casting shadows.
    use fanalor_scene::{
        AudioListener, Camera3D, CameraFollow3D, CharacterBody3D, DirectionalLight3D,
        Environment3D, RigidBody3D,
    };
    let scene = read(&dir, "assets/scenes/main.ron");
    let capsule = format!(
        "{}{}",
        fanalor_assets::meshes::BUILTIN_PREFIX,
        fanalor_assets::BuiltinMesh::Capsule.name()
    );
    let mut parts: Vec<String> = [
        Camera3D::NAME,
        CameraFollow3D::NAME,
        AudioListener::NAME,
        CharacterBody3D::NAME,
        DirectionalLight3D::NAME,
        Environment3D::NAME,
        RigidBody3D::NAME,
    ]
    .iter()
    .map(|name| format!("\"{name}\""))
    .collect();
    parts.extend([capsule, "shadows:Some(())".to_owned()]);
    for part in parts {
        assert!(scene.contains(&part), "the 3D scene has {part}");
    }
}
