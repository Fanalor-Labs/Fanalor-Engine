//! A click on the TV switches its game off and on (stage 178): its
//! collider, the level's `UBX_TV_01`, is `Pickable` in the shipped scene,
//! and the camera stood before the screen clicks through the middle of
//! the picture onto it — headless.

use courtyard::TvBall;
use fanalor_core::{Headless, MouseButton, PointerEventKind};
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::{CameraFollow3D, Pickable, Transform2D, Transform3D};

#[path = "support/session.rs"]
mod session;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;

/// Where the TV's ball is.
fn ball(session: &Headless) -> Vec2 {
    let world = session.world();
    let (ball, _) = world.query::<TvBall>().next().expect("the TV has a ball");
    world
        .get::<Transform2D>(ball)
        .expect("a placed ball")
        .translation
}

/// A left click at the middle of the picture: the clicks it gave.
fn click(session: &mut Headless) -> usize {
    let middle = Vec2::new(WIDTH as f32, HEIGHT as f32) / 2.0;
    session.input_mut().on_cursor_moved(middle);
    session.input_mut().on_mouse_button(MouseButton::Left, true);
    session.step(1, session::FRAME);
    session
        .input_mut()
        .on_mouse_button(MouseButton::Left, false);
    session.step(1, session::FRAME);
    session
        .pointer_events_3d()
        .iter()
        .filter(|e| e.kind == PointerEventKind::Click(MouseButton::Left))
        .count()
}

#[test]
fn a_click_on_the_tv_switches_its_game_off_and_on() {
    let mut session = session::open(session::app(), WIDTH, HEIGHT);
    let world = session.world_mut();
    let collider = session::named(world, courtyard::tv::COLLIDER);
    assert!(
        world.get::<Pickable>(collider).is_some(),
        "shipped pickable"
    );
    // The yard's camera, off the player, before the screen (facing −X).
    let screen = session::named(world, "TV Screen");
    let at = world
        .get::<Transform3D>(screen)
        .expect("the screen is placed")
        .translation;
    let camera = session::named(world, "Camera");
    world.remove::<CameraFollow3D>(camera);
    world.insert(
        camera,
        Transform3D::from_translation(at - Vec3::X * 2.4)
            .with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
    );
    session.step(2, session::FRAME);
    assert!(session.world().is_alive(collider), "still the scene's");
    assert_eq!(click(&mut session), 1, "one click on the TV");
    let stopped = ball(&session);
    session.step(10, session::FRAME);
    assert_eq!(ball(&session), stopped, "switched off, the ball stands");
    assert_eq!(click(&mut session), 1);
    session.step(10, session::FRAME);
    assert_ne!(ball(&session), stopped, "switched on, it plays again");
}
