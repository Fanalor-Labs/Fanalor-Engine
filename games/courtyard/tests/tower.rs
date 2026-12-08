//! The tower climbed as a player climbs it: put at its foot in the
//! garden, walked by the keys up its four flights — west, east, west,
//! east, turning on each landing — and along its top floor to the gem up
//! there, which it takes. The camera is not turned, so the keys walk along
//! the world's axes: forward −Z, right +X.

use courtyard::Player;
use fanalor_core::Headless;
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_scene::Transform3D;

#[path = "support/session.rs"]
mod session;

/// How high the top floor is (the generator's `tower_top`).
const TOP: f32 = 16.2;

fn at(session: &Headless, player: Entity) -> Vec3 {
    session
        .world()
        .get::<Transform3D>(player)
        .expect("placed")
        .translation
}

/// Holds `action` until `done` says the player has got there, for at most
/// 15 s; fails, saying where it got to, if it never does.
fn walk(
    session: &mut Headless,
    player: Entity,
    action: &str,
    done: impl Fn(Vec3) -> bool,
    leg: &str,
) {
    assert!(session.press(action), "the input map binds {action}");
    let mut frames = 0;
    while !done(at(session, player)) {
        session.step(1, session::FRAME);
        frames += 1;
        assert!(
            frames < 15 * 60,
            "{leg}: stuck at {} after {frames} frames",
            at(session, player)
        );
    }
    session.release(action);
    // Let it come to a stand.
    session.step(20, session::FRAME);
    eprintln!("{leg}: {} after {frames} frames", at(session, player));
}

#[test]
fn a_player_climbs_the_tower_and_takes_the_gem_on_top() {
    let mut session = session::open(session::app(), 640, 360);
    session.step(1, session::FRAME);
    let player = session::named(session.world(), "Player");
    // At the tower's foot, outside its doorway, in the near lane.
    session.world_mut().insert(
        player,
        Transform3D::from_translation(Vec3::new(-2.0, 0.92, -15.75)),
    );
    session.step(10, session::FRAME);

    let west = |x: f32| move |p: Vec3| p.x < x;
    let east = |x: f32| move |p: Vec3| p.x > x;
    let far = |p: Vec3| p.z < -17.25;
    let near = |p: Vec3| p.z > -15.75;
    // Four flights: the near lane west from the ground, the far lane east,
    // and again; a landing between each.
    for flight in 0..4 {
        let floor = 4.05 * (flight + 1) as f32;
        if flight % 2 == 0 {
            walk(&mut session, player, "move_left", west(-11.2), "up west");
            if flight < 3 {
                walk(&mut session, player, "move_forward", far, "across");
            }
        } else {
            walk(&mut session, player, "move_right", east(-3.75), "up east");
            walk(&mut session, player, "move_back", near, "across");
        }
        let y = at(&session, player).y - 0.9;
        assert!(
            (y - floor).abs() < 0.1,
            "flight {}: standing at {y} m, its landing is at {floor} m",
            flight + 1
        );
    }
    // Along the top floor to the gem at its west end.
    walk(
        &mut session,
        player,
        "move_left",
        west(-10.5),
        "the top floor",
    );
    let top = at(&session, player);
    assert!((top.y - 0.9 - TOP).abs() < 0.1, "on the top floor: {top}");
    let gems = session
        .world()
        .get::<Player>(player)
        .expect("the player")
        .gems;
    assert_eq!(gems, 1, "the gem up there was taken");
}
