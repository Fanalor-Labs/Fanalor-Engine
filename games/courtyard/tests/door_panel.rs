//! The door's panel (stage 179b): a click on its Open button swings the
//! door open on the server, its Close button shut — from a client of a
//! dedicated server, the click sent over a link that waits 60 ms and loses
//! one datagram in twenty, and from a run alone. The camera is taken off
//! the player and stood before the panel; the button's middle is where the
//! panel's points put it, seen through that camera — headless.

use std::f32::consts::FRAC_PI_2;

use courtyard::door;
use fanalor_core::{Headless, MouseButton};
use fanalor_ecs::World;
use fanalor_render::glam::{Affine3A, Vec2, Vec3};
use fanalor_scene::{Camera3D, CameraFollow3D, RigidBody3D, Transform3D, UiLayout, UiPanel3D};

#[path = "support/netplay.rs"]
mod netplay;
#[path = "support/session.rs"]
mod session;

use netplay::Match;

const SCREEN: Vec2 = Vec2::new(640.0, 360.0);
/// Open, past this: 80°.
const OPEN: f32 = 80.0 * FRAC_PI_2 / 90.0;
/// Shut, under this: 10°.
const SHUT: f32 = 10.0 * FRAC_PI_2 / 90.0;

/// Takes the yard's camera off the player and stands it 1.5 m before the
/// panel, looking at it; where the camera is.
fn before_the_panel(world: &mut World) -> Affine3A {
    let panel = session::named(world, door::PANEL);
    let at = world
        .get::<Transform3D>(panel)
        .expect("the panel is placed")
        .translation;
    let camera = session::named(world, "Camera");
    world.remove::<CameraFollow3D>(camera);
    let placement = Transform3D::from_translation(at + Vec3::Z * 1.5);
    world.insert(camera, placement);
    placement.matrix()
}

/// Where `button`'s middle is seen on the screen from `camera`.
fn seen(world: &World, camera: Affine3A, button: &str) -> Vec2 {
    let panel = session::named(world, door::PANEL);
    let face = world.get::<UiPanel3D>(panel).expect("a panel");
    let picture = face.picture().expect("drawn");
    let button = session::named(world, button);
    let rect = UiLayout::panel(world, panel, picture.points)
        .rect(button)
        .expect("laid out on the panel");
    let middle = (rect.min + rect.max) / 2.0;
    let local = Vec3::new(
        (middle.x / picture.points.x - 0.5) * face.size.x,
        (0.5 - middle.y / picture.points.y) * face.size.y,
        0.0,
    );
    let placement = world.get::<Transform3D>(panel).expect("placed").matrix();
    let camera3d = world
        .get::<Camera3D>(session::named(world, "Camera"))
        .expect("a camera");
    camera3d
        .world_to_viewport(camera, SCREEN, placement.transform_point3(local))
        .expect("in front of the camera")
}

/// Points `end`'s cursor at `at` and presses and lets go of the left
/// button, a frame each, through `step`.
fn click(end: &mut Headless, at: Vec2, step: &mut dyn FnMut(&mut Headless)) {
    end.input_mut().on_cursor_moved(at);
    step(end);
    for down in [true, false] {
        end.input_mut().on_mouse_button(MouseButton::Left, down);
        step(end);
    }
}

fn angle(end: &Headless) -> f32 {
    door::angle(end.world()).expect("the door is there")
}

#[test]
fn a_clients_click_swings_the_door_on_the_server() {
    let mut game = Match::with_screens(SCREEN);
    game.start();
    let camera = before_the_panel(game.clients[0].world_mut());
    game.step(2);
    assert!(angle(&game.server) < SHUT, "shut to start");
    for (button, done) in [
        (door::OPEN, (|a: f32| a > OPEN) as fn(f32) -> bool),
        (door::CLOSE, |a: f32| a < SHUT),
    ] {
        let at = seen(game.clients[0].world(), camera, button);
        // The client's frames; the server and the other client run with
        // it, as `Match::step` runs them.
        let [client, other] = &mut game.clients;
        let server = &mut game.server;
        click(client, at, &mut |end| {
            server.step(1, netplay::FRAME);
            end.step(1, netplay::FRAME);
            other.step(1, netplay::FRAME);
        });
        assert!(
            game.until(2.0, |game| done(angle(&game.server))),
            "{button}: the door at {}° on the server after 2 s",
            angle(&game.server).to_degrees()
        );
    }
}

#[test]
fn alone_a_click_swings_the_door() {
    let mut end = session::open(session::app(), SCREEN.x as u32, SCREEN.y as u32);
    let camera = before_the_panel(end.world_mut());
    end.step(2, session::FRAME);
    assert!(angle(&end) < SHUT, "shut to start");
    for (button, done) in [
        (door::OPEN, (|a: f32| a > OPEN) as fn(f32) -> bool),
        (door::CLOSE, |a: f32| a < SHUT),
    ] {
        let at = seen(end.world(), camera, button);
        click(&mut end, at, &mut |end| end.step(1, session::FRAME));
        let frames = (2.0 / session::FRAME) as u32;
        let took = (0..frames).find(|_| {
            end.step(1, session::FRAME);
            done(angle(&end))
        });
        assert!(
            took.is_some(),
            "{button}: the door at {}° after 2 s",
            angle(&end).to_degrees()
        );
    }
}

#[test]
fn a_door_sent_open_and_shoved_swings_back_open() {
    let mut end = session::open(session::app(), SCREEN.x as u32, SCREEN.y as u32);
    let camera = before_the_panel(end.world_mut());
    end.step(2, session::FRAME);
    let at = seen(end.world(), camera, door::OPEN);
    click(&mut end, at, &mut |end| end.step(1, session::FRAME));
    // Open and settled: the motor off, the spring holding it there.
    end.step((3.0 / session::FRAME) as u32, session::FRAME);
    assert!(angle(&end) > OPEN, "{}°", angle(&end).to_degrees());
    // A shove back towards the doorway, as a player walking into it.
    // Held against it for a third of a second, a push the hinge's
    // constraint and the spring cannot shrug off in one step.
    let shoved = session::named(end.world(), door::DOOR);
    for _ in 0..(0.3 / session::FRAME) as u32 {
        end.world_mut()
            .get_mut::<RigidBody3D>(shoved)
            .expect("the door's body")
            .angular_velocity = Vec3::new(0.0, -3.0, 0.0);
        end.step(1, session::FRAME);
    }
    let pushed = angle(&end);
    assert!(
        pushed < 70f32.to_radians(),
        "shoved to {}°",
        pushed.to_degrees()
    );
    // The spring alone, its rest open, swings it back: no brake holds it
    // where it was shoved. It is a soft spring (0.15 Hz), and the shove
    // carries the door past the doorway first, so it takes its time.
    end.step((8.0 / session::FRAME) as u32, session::FRAME);
    assert!(
        angle(&end) > OPEN,
        "back to {}° from {}°",
        angle(&end).to_degrees(),
        pushed.to_degrees()
    );
}
