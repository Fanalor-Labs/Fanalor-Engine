use super::*;

fn scratch() -> fanalor_testkit::Scratch {
    fanalor_testkit::Scratch::new("fanalor-new-game")
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A scratch workspace holding the engine assets either dimension copies.
fn scratch_workspace() -> fanalor_testkit::Scratch {
    let root = scratch();
    for path in COPIED.iter().chain(&COPIED_2D) {
        let to = root.join("assets").join(path);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("dir");
        std::fs::copy(workspace().join("assets").join(path), to).expect("the engine's asset");
    }
    root
}

fn read(dir: &Path, path: &str) -> String {
    std::fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// FNV-1a, 64 bits: a digest that is the same on every platform and every
/// toolchain, unlike `DefaultHasher`'s.
fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[test]
fn a_name_becomes_a_package_a_crate_a_type_and_a_title() {
    let names = Names::new("space-trader-2", None).expect("a good name");
    assert_eq!(names.krate, "space_trader_2");
    assert_eq!(names.type_name, "SpaceTrader2");
    assert_eq!(names.title, "Space Trader 2");
    let titled = Names::new("st", Some("Space \"Trader\"")).expect("titled");
    assert_eq!(titled.title, "Space \"Trader\"");
    assert_eq!(escape(&titled.title), "Space \\\"Trader\\\"");
}

#[test]
fn names_cargo_or_the_template_would_refuse_are_refused() {
    for bad in [
        "",
        "My-Game",
        "2fast",
        "a--b",
        "trailing-",
        "with space",
        "game",
        "tick",
    ] {
        assert!(Names::new(bad, None).is_err(), "{bad:?}");
    }
}

#[test]
fn a_new_game_has_every_file_filled_in_and_packages_as_it_is() {
    for (dimension, package, title) in [
        (Dimension::D2, "my-game", "My Game"),
        (Dimension::D3, "my-3d-game", "My 3d Game"),
    ] {
        let root = scratch_workspace();
        let names = Names::new(package, None).expect("a name");

        let dir = create(&root, &names, dimension).expect("made");

        for (path, _) in dimension.files() {
            let text = read(&dir, path);
            assert!(
                !text.contains("{{"),
                "{path} still has a placeholder:\n{text}"
            );
        }
        for path in dimension.copied() {
            assert!(dir.join("assets").join(path).is_file(), "{path}");
        }
        let lib = read(&dir, "src/lib.rs");
        let game = names.type_name.as_str();
        assert!(lib.contains(&format!("pub struct {game};")), "{lib}");
        assert!(lib.contains(&format!("export_game!({game})")), "{lib}");

        // The manifest is a build `dist` and `dist --web` plan as they are,
        // and the pack the web build fetches holds the game's assets.
        let plan = crate::dist::plan(&dir.join("build.ron"), &root.join("dist")).expect("plans");
        assert_eq!(plan.manifest.name, title);
        let web = crate::web::plan(&plan, &root.join("dist"));
        assert_eq!(web.cargo_args, ["--package", package]);
        let packed: Vec<String> = crate::pack::files(&plan)
            .expect("packs")
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        for path in dimension
            .files()
            .filter_map(|(path, _)| path.strip_prefix("assets/"))
            .chain(dimension.copied())
        {
            let shipped = format!("{}/{path}", crate::dist::SHIPPED_ASSETS);
            assert!(packed.contains(&shipped), "{shipped} in {packed:?}");
        }

        assert!(
            create(&root, &names, dimension).is_err(),
            "never over a game"
        );
    }
}

#[test]
fn the_2d_template_is_0_4_s_with_132_s_renames() {
    // What `new-game my-game` writes, file by file, as main wrote it at
    // fa00061: 0.4's template with stage 132's renames (and the project's,
    // and the library opened through `open_built`). `--3d` changes none of
    // it; a change to the 2D template is made here on purpose, or not at
    // all.
    const PINNED: [(&str, u64); 8] = [
        ("Cargo.toml", 0x7121_ee1b_f852_06cb),
        ("src/main.rs", 0x4953_f52f_7bd3_c3b8),
        ("tests/lobby.rs", 0x9226_2923_b0f2_e8e1),
        ("build.ron", 0x9048_8112_14a7_6fb2),
        ("README.md", 0x81ca_d60b_f91c_eb05),
        ("src/lib.rs", 0x9da3_c926_6487_f0c6),
        ("tests/plugin.rs", 0xa79e_4fc3_9083_57e5),
        ("assets/scenes/main.ron", 0x984c_bf0b_cc16_d3bb),
    ];
    let root = scratch_workspace();
    let names = Names::new("my-game", None).expect("a name");
    let dir = create(&root, &names, Dimension::D2).expect("made");

    let written: Vec<(&str, u64)> = Dimension::D2
        .files()
        .map(|(path, _)| (path, digest(read(&dir, path).as_bytes())))
        .collect();
    assert_eq!(written, PINNED);
    let copied: Vec<&str> = Dimension::D2.copied().collect();
    assert_eq!(
        copied,
        [
            "default.layers.ron",
            "default.buses.ron",
            "fonts/Ubuntu-Light.ttf",
            "fonts/UFL.txt",
            "prefabs/options.prefab.ron",
            "prefabs/lobby.prefab.ron",
            "default.input.ron",
            "sprites/checker.png",
        ]
    );
    for path in ["editor.ron", "assets/default.render.ron"] {
        assert!(!dir.join(path).exists(), "a 2D game has no {path}");
    }
}

#[test]
fn nothing_records_the_dimension_a_game_was_made_with() {
    // The same name both ways: the files they share are the same bytes —
    // the manifest above all, so a build never knows — and each takes the
    // other's first scene as a scene of its own, packaged as its own.
    let root_2d = scratch_workspace();
    let root_3d = scratch_workspace();
    let names = Names::new("either", None).expect("a name");
    let flat = create(&root_2d, &names, Dimension::D2).expect("2D");
    let deep = create(&root_3d, &names, Dimension::D3).expect("3D");
    for (path, _) in SHARED {
        assert_eq!(read(&flat, path), read(&deep, path), "{path}");
    }

    let registry = fanalor_scene::ComponentRegistry::with_defaults();
    for (game, other, added) in [
        (&flat, &deep, "scenes/level3d.ron"),
        (&deep, &flat, "scenes/menu2d.ron"),
    ] {
        let scene = read(other, "assets/scenes/main.ron");
        std::fs::write(game.join("assets").join(added), scene).expect("added");
        let (seen, outdated) =
            crate::migrate::survey(&game.join("assets"), &registry).expect("reads");
        assert_eq!(seen, 4, "both scenes and the two prefabs");
        assert!(outdated.is_empty(), "{outdated:#?}");
        let plan = crate::dist::plan(&game.join("build.ron"), Path::new("out")).expect("plans");
        let packed = crate::pack::files(&plan).expect("packs");
        assert!(packed.iter().any(|(path, _)| path.ends_with(added)));
    }
}

#[test]
fn the_3d_input_map_is_the_engine_s_with_look_actions() {
    use fanalor_core::{ActionMap, Binding, Direction, MouseAxis, PadAxis};

    let engine_path = workspace().join("assets/default.input.ron");
    let engine = ActionMap::from_ron(
        &read(&workspace(), "assets/default.input.ron"),
        &engine_path,
    )
    .expect("the engine's map reads");
    let root = scratch_workspace();
    let names = Names::new("deep", None).expect("a name");
    let dir = create(&root, &names, Dimension::D3).expect("made");
    let path = dir.join("assets/default.input.ron");
    let deep = ActionMap::from_ron(&read(&dir, "assets/default.input.ron"), &path)
        .expect("the 3D map reads");

    // Every action of the engine's, bound alike — but jump, which W and Up
    // do not press in 3D: they walk forward.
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
            .collect();
        assert_eq!(deep.bindings(name), expected.as_slice(), "{name}");
    }

    // And four looks, each on the right stick and the mouse's motion, up
    // being up for both.
    let mut looks: Vec<&str> = deep.names().filter(|name| !engine.contains(name)).collect();
    looks.sort_unstable();
    assert_eq!(looks, ["look_down", "look_left", "look_right", "look_up"]);
    for (look, stick, mouse, direction) in [
        (
            "look_left",
            PadAxis::RightStickX,
            MouseAxis::X,
            Direction::Negative,
        ),
        (
            "look_right",
            PadAxis::RightStickX,
            MouseAxis::X,
            Direction::Positive,
        ),
        (
            "look_down",
            PadAxis::RightStickY,
            MouseAxis::Y,
            Direction::Negative,
        ),
        (
            "look_up",
            PadAxis::RightStickY,
            MouseAxis::Y,
            Direction::Positive,
        ),
    ] {
        let bindings = deep.bindings(look);
        assert_eq!(bindings[0], Binding::PadAxis(stick, direction), "{look}");
        assert!(
            matches!(
                bindings[1],
                Binding::MouseMotion { axis, direction: way, scale }
                    if axis == mouse && way == direction && scale == 0.002
            ),
            "{look}: {bindings:?}"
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
    let dir = create(&root, &names, Dimension::D3).expect("made");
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

#[test]
fn a_new_game_s_scenes_are_as_an_editor_saves_them() {
    // `cargo xtask migrate --check` passes over a game just made — its
    // scene and the prefabs it copies — with a title that needs escaping
    // too, in either dimension.
    let root = scratch_workspace();
    let registry = fanalor_scene::ComponentRegistry::with_defaults();
    for dimension in [Dimension::D2, Dimension::D3] {
        for (package, title) in [("my-game", None), ("quoted", Some("A \"Quoted\" Game"))] {
            let package = format!("{package}-{dimension:?}").to_lowercase();
            let names = Names::new(&package, title).expect("a name");
            let dir = create(&root, &names, dimension).expect("made");
            let (seen, outdated) =
                crate::migrate::survey(&dir.join("assets"), &registry).expect("reads");
            assert_eq!(seen, 3, "the scene and the two prefabs");
            assert!(outdated.is_empty(), "{outdated:#?}");
        }
    }
}
