//! The game loaded as the editor loads it — from its library, checked by
//! its stamp — and its first scene played headless: the character walks
//! forward, takes the gem in its way and shoves the crate behind it; put
//! before the door, it walks the door open on its hinge and through.

use std::path::Path;

use courtyard::{Player, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::game::built::open_built;
use fanalor_core::game::library::GameLibrary;
use fanalor_core::{App, Headless, WindowConfig};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::animator::ParamValue;
use fanalor_scene::{Animator, Name, Transform3D};

const FRAME: f32 = 1.0 / 60.0;

/// The library cargo built for this run, opened as the editor opens it:
/// of the copies cargo has left (one per feature set it built the game
/// with), the newest this build's stamp accepts.
fn built_library() -> GameLibrary {
    open_built(Path::new(env!("CARGO_BIN_EXE_courtyard")), "courtyard")
        .unwrap_or_else(|e| panic!("{e}"))
}

fn named(world: &World, name: &str) -> Entity {
    world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == name)
        .map(|(entity, _)| entity)
        .unwrap_or_else(|| panic!("the scene has no {name}"))
}

fn at(session: &Headless, entity: Entity) -> Transform3D {
    *session.world().get::<Transform3D>(entity).expect("placed")
}

/// The speed the character's animator was last told, which its blend
/// tree mixes idle, walk and run by.
fn animated_speed(session: &Headless) -> f32 {
    let world = session.world();
    let character = named(world, "Character");
    match world
        .get::<Animator>(character)
        .and_then(|animator| animator.parameter(courtyard::animate::SPEED))
    {
        Some(ParamValue::Float(speed)) => speed,
        other => panic!("the character's animator has no speed: {other:?}"),
    }
}

fn gems(session: &Headless) -> u32 {
    let world = session.world();
    world.query::<Player>().map(|(_, p)| p.gems).sum()
}

#[test]
fn the_editor_can_load_and_play_the_game() {
    let library = built_library();
    let app = App::new(WindowConfig::default()).with_game(library.new_game());
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    let mut session = Headless::open(app, &scene).expect("the first scene loads");
    session.step(10, FRAME);

    let player = named(session.world(), "Player");
    let crate_1 = named(session.world(), "Crate 1");
    let door = named(session.world(), "Door");
    let start = at(&session, player).translation;
    let crate_from = at(&session, crate_1).translation;
    let door_from = at(&session, door).rotation;
    assert!(
        (start.y - 0.9).abs() < 0.05,
        "the character stands on the floor: {start}"
    );
    assert_eq!(gems(&session), 0);

    // Forward is away from the camera: −Z. The first gem lies 2 m ahead,
    // the first crate's face 4 m.
    assert!(
        session.press("move_forward"),
        "the input map binds move_forward"
    );
    session.step(240, FRAME);
    let walking = animated_speed(&session);
    session.release("move_forward");
    let walked = at(&session, player).translation;
    let crate_to = at(&session, crate_1).translation;
    assert!(
        walked.z < start.z - 3.0,
        "the character walked forward: {walked}"
    );
    assert_eq!(gems(&session), 1, "the gem in its way was taken");
    assert!(
        walking > 1.0,
        "the blend tree was told the character walks: {walking} m/s"
    );
    assert!(
        crate_to.z < crate_from.z - 0.5,
        "the crate was pushed: {crate_from} to {crate_to}"
    );
    assert!(
        (crate_to.x - crate_from.x).abs() < 0.5,
        "straight ahead: {crate_from} to {crate_to}"
    );

    // Before the door, 2 m out, and walking into it: it turns on its hinge.
    let hinge = at(&session, door).translation;
    let before = Vec3::new(hinge.x + 0.56, 0.9, hinge.z + 2.0);
    session
        .world_mut()
        .insert(player, Transform3D::from_translation(before));
    session.step(2, FRAME);
    session.press("move_forward");
    // The widest it stood open: it closes itself once let go.
    let mut swung: f32 = 0.0;
    for _ in 0..150 {
        session.step(1, FRAME);
        let angle = at(&session, door).rotation.angle_between(door_from);
        swung = swung.max(angle.to_degrees());
    }
    session.release("move_forward");
    assert!(swung > 45.0, "the door opened {swung}°");
    let through = at(&session, player).translation;
    assert!(
        through.z < hinge.z,
        "the character walked through the doorway: {through}"
    );
    eprintln!(
        "walked {start} to {walked} (animated at {walking:.2} m/s); crate {crate_from} to {crate_to}; \
         door swung {swung:.1}°; through to {through}"
    );
}
