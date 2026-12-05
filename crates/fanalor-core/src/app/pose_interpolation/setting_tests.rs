//! Where the switch comes from: the render settings file, or code.

use super::*;

#[test]
fn the_setting_is_read_from_the_render_settings() {
    let root = fanalor_testkit::scratch_root();
    let mut app = App::default();
    app.load_physics_interpolation(&root);
    assert!(!app.physics_interpolation(), "no file: off");
    std::fs::write(
        root.join(DEFAULT_RENDER_SETTINGS),
        "(version: 1, physics_interpolation: true)",
    )
    .expect("writes");
    let path = fanalor_assets::AssetPath::new(DEFAULT_RENDER_SETTINGS).expect("a path");
    assert!(app.reload_physics_interpolation(&path, &root));
    assert!(app.physics_interpolation());
    let other = fanalor_assets::AssetPath::new("default.input.ron").expect("a path");
    assert!(!app.reload_physics_interpolation(&other, &root));
}

#[test]
fn a_choice_made_in_code_stands_unless_the_file_names_the_field() {
    let root = fanalor_testkit::scratch_root();
    let mut app = App::default();
    app.set_physics_interpolation(true);
    // The window opening: no file, so the code's choice stands.
    app.load_physics_interpolation(&root);
    assert!(app.physics_interpolation(), "no file: still on");
    // A file that does not name the field leaves it too.
    std::fs::write(root.join(DEFAULT_RENDER_SETTINGS), "(version: 1, msaa: 1)").expect("writes");
    app.load_physics_interpolation(&root);
    assert!(app.physics_interpolation(), "not named: still on");
    // A file that names it wins (and says so, as a warning).
    std::fs::write(
        root.join(DEFAULT_RENDER_SETTINGS),
        "(version: 1, physics_interpolation: false)",
    )
    .expect("writes");
    app.load_physics_interpolation(&root);
    assert!(!app.physics_interpolation(), "named: the file's");
    // Taken out of the file again: back to what the code chose.
    std::fs::write(root.join(DEFAULT_RENDER_SETTINGS), "(version: 1)").expect("writes");
    app.load_physics_interpolation(&root);
    assert!(app.physics_interpolation(), "the code's again");
    // A broken file names nothing.
    std::fs::write(root.join(DEFAULT_RENDER_SETTINGS), "(version: 1, msaa: 3)").expect("writes");
    app.load_physics_interpolation(&root);
    assert!(app.physics_interpolation());
}
