use super::*;

#[test]
fn the_2d_template_is_pinned_file_by_file() {
    // What `new-game my-game` writes, file by file: 0.4's template with
    // stage 132's renames (and the project's, and the library opened
    // through `open_built`), as main wrote it at fa00061 — but for its
    // game, scene and test, re-digested by stage 170b on purpose for the
    // side-view character with a jump the user chose (decision 170b), and
    // again by its review: a test of a press between two steps, and the
    // floor down to the camera's lower edge; and by stage 173b for its
    // `main.rs` and `tests/lobby.rs`, which build `WindowConfig` and the
    // lobby's options through setters now that they are non-exhaustive,
    // and again for `main.rs`'s chain indented as rustfmt writes it; and
    // by stage 176 for its scene, written at scene format version 3; by
    // d173 for `start`, which moved from `main.rs` to the library; and by
    // stage 192a for its scene again, at version 4.
    // `--3d` changes none of it; a change to the 2D template is made here
    // on purpose, or not at all.
    const PINNED: [(&str, u64); 9] = [
        ("Cargo.toml", 0x7121_ee1b_f852_06cb),
        ("src/main.rs", 0xf3ec_ef20_f8a1_7765),
        ("src/start.rs", 0x3cc3_8733_d3f9_901c),
        ("tests/lobby.rs", 0xca14_77f3_93a0_ddd2),
        ("build.ron", 0x9048_8112_14a7_6fb2),
        ("README.md", 0x81ca_d60b_f91c_eb05),
        ("src/lib.rs", 0x8808_7b9a_674c_b9f4),
        ("tests/plugin.rs", 0x4cc0_a6be_a431_82c1),
        ("assets/scenes/main.ron", 0x2aa1_02f6_1c8b_3e9f),
    ];
    let root = scratch_workspace();
    let names = Names::new("my-game", None).expect("a name");
    let dir = create(&root, &names, Dimension::D2, &Taken::always()).expect("made");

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

    // Seen from the side: a character with a box, on a floor with one.
    use fanalor_scene::{CharacterBody2D, Collider2D};
    let scene = read(&dir, "assets/scenes/main.ron");
    let quoted = |name: &str| format!("\"{name}\"");
    assert_eq!(scene.matches(&quoted(CharacterBody2D::NAME)).count(), 1);
    assert_eq!(scene.matches(&quoted(Collider2D::NAME)).count(), 2);
}
