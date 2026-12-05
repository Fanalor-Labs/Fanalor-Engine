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
