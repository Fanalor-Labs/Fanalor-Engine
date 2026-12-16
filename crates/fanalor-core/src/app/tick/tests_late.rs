//! The late turn (stage 176): once a frame after the steps, before 3D IK
//! and the camera rigs, only while the world is live; its hook beside the
//! game's, handed no events — `update` had them — but the physics the
//! steps left.

use super::*;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Collider2D, RigidBody2D, Sensor, Transform2D};
use std::cell::RefCell;
use std::rc::Rc;

const FRAME: f32 = 1.0 / 60.0;

/// What each hook saw, in the order the hooks ran: its name, the body's
/// height and how many collision events it was handed.
type Seen = Rc<RefCell<Vec<(&'static str, f32, usize)>>>;

/// A static sensor box at the origin, and a ball falling into it from
/// just above.
fn app_with_a_ball_falling_into_a_trigger(seen: &Seen) -> App {
    let mut app = App {
        gravity: Vec2::new(0.0, -10.0),
        ..Default::default()
    };
    let trigger = app.world.spawn();
    app.world.insert(trigger, Transform2D::default());
    app.world.insert(
        trigger,
        Collider2D::Box {
            half_extents: Vec2::splat(1.0),
        },
    );
    app.world.insert(trigger, Sensor);
    let ball = app.world.spawn();
    app.world
        .insert(ball, Transform2D::from_translation(Vec2::new(0.0, 1.0)));
    app.world.insert(ball, Collider2D::Circle { radius: 0.5 });
    app.world.insert(ball, RigidBody2D::new_dynamic(1.0));
    let height = move |tick: &Tick<'_>| {
        tick.world
            .get::<Transform2D>(ball)
            .map_or(f32::NAN, |t| t.translation.y)
    };
    let (early, late) = (seen.clone(), seen.clone());
    app.with_update(move |tick| {
        early
            .borrow_mut()
            .push(("update", height(tick), tick.events.len()));
    })
    .with_late_update(move |tick| {
        late.borrow_mut()
            .push(("late", height(tick), tick.events.len()));
    })
}

#[test]
fn the_late_tick_runs_once_a_frame_after_the_steps_and_is_handed_no_events() {
    let seen = Seen::default();
    let mut app = app_with_a_ball_falling_into_a_trigger(&seen).with_simulation();
    app.advance(FRAME);
    app.advance(FRAME);
    let seen = seen.borrow();
    let order: Vec<&str> = seen.iter().map(|s| s.0).collect();
    assert_eq!(order, ["update", "late", "update", "late"]);
    // Each late turn sees the frame's step: the ball lower than the update
    // before it saw.
    for frame in seen.chunks(2) {
        assert!(frame[1].1 < frame[0].1, "{frame:?}");
    }
    // The overlap begins on the first step: the second update is handed it,
    // once; neither late turn is.
    let events: Vec<usize> = seen.iter().map(|s| s.2).collect();
    assert_eq!(events, [0, 0, 1, 0]);
}

#[test]
fn the_late_tick_does_not_run_while_the_world_is_stopped() {
    let seen = Seen::default();
    let mut app = app_with_a_ball_falling_into_a_trigger(&seen);
    app.advance(FRAME);
    assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
}
