//! The game loaded as the editor loads it — from its library, checked by
//! its stamp — and its first scene played headless: the camera turned by
//! the right stick, then a key held, and the character walking where the
//! camera looks.

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_core::game::built::open_built;
use fanalor_core::game::library::GameLibrary;
use fanalor_core::{App, Headless, WindowConfig};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_scene::{AudioListener, Name, Transform3D};
use {{crate}}::FIRST_SCENE;

const FRAME: f32 = 1.0 / 60.0;

/// The library cargo built for this run, opened as the editor opens it:
/// of the copies cargo has left (one per feature set it built the game
/// with), the newest this build's stamp accepts.
fn built_library() -> GameLibrary {
    open_built(Path::new(env!("CARGO_BIN_EXE_{{package}}")), "{{package}}")
        .unwrap_or_else(|e| panic!("{e}"))
}

fn named(session: &Headless, name: &str) -> Entity {
    session
        .world()
        .query::<Name>()
        .find(|(_, named)| named.as_str() == name)
        .map(|(entity, _)| entity)
        .unwrap_or_else(|| panic!("the scene has a {name}"))
}

fn place(session: &Headless, entity: Entity) -> Transform3D {
    *session.world().get::<Transform3D>(entity).expect("placed")
}

/// `v` along the ground: its y dropped, normalised.
fn level(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z).normalize_or_zero()
}

#[test]
fn the_editor_can_load_and_play_the_game() {
    let library = built_library();
    // With `App::new`'s gravity, as the binary and the editor play it.
    let app = App::new(WindowConfig::default()).with_game(library.new_game());
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    let mut session = Headless::open(app, &scene).expect("the first scene loads");
    let (player, camera) = (named(&session, "Player"), named(&session, "Camera"));
    let ears = session.world().get::<AudioListener>(camera);
    assert!(
        ears.is_some_and(|ears| ears.active),
        "3D sound is heard at the camera"
    );
    session.step(30, FRAME);

    // A sixth of a second of the right stick turns the camera right.
    assert!(
        session.press("look_right"),
        "the input map binds look_right"
    );
    session.step(10, FRAME);
    assert!(session.release("look_right"));
    session.step(5, FRAME);
    let looks = level(place(&session, camera).rotation * Vec3::NEG_Z);
    let turned = looks.angle_between(Vec3::NEG_Z).to_degrees();
    assert!(turned > 10.0, "the camera turned {turned:.1}°, to {looks}");

    // A second of W walks the character where the camera looks.
    let from = place(&session, player).translation;
    assert!(session.press("move_up"), "the input map binds move_up");
    session.step(60, FRAME);
    let walked = (place(&session, player).translation - from).with_y(0.0);
    assert!(walked.length() > 2.0, "the character walked {walked}");
    let off = walked.angle_between(looks).to_degrees();
    assert!(off < 2.0, "it walked {off:.2}° off where the camera looks");
}
