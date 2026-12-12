use super::*;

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
    let dir = create(&root, &names, Dimension::D2, &Taken::template()).expect("made");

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
