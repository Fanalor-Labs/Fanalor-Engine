//! Every bounce off a brick breaks it: the ball shot at the wall from
//! along its whole width at many angles — into faces, corners and the
//! channels beside the side walls — and each bounce off a brick checked
//! three steps on (the step after the bounce reports the touch, as the
//! state it begins in, and the game reads a step's collisions in the next
//! fixed tick). The ball is fast enough at 60 Hz to be stopped ahead of
//! the solve, exactly at a brick's face (d091); before a pair that close
//! counted as touching (`SolverParams::touching_distance`), most of those
//! bounces broke nothing.

use breakout::{Ball, Breakout, Brick, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Collider2D, RigidBody2D, Transform2D};

const FRAME: f32 = 1.0 / 60.0;

fn session() -> Headless {
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    Headless::open(App::default().with_game(Breakout::default()), &scene).expect("the level loads")
}

fn ball(session: &Headless) -> Entity {
    session
        .world()
        .query::<Ball>()
        .next()
        .map(|(e, _)| e)
        .expect("a ball")
}

/// The ball's radius as the scene places it.
fn radius(session: &Headless, ball: Entity) -> f32 {
    let world = session.world();
    let scale = world.get::<Transform2D>(ball).expect("placed").scale.x;
    match world.get::<Collider2D>(ball) {
        Some(Collider2D::Circle { radius }) => radius * scale,
        other => panic!("the ball is a circle: {other:?}"),
    }
}

/// The bricks the ball, at `at` with its surface `radius` out, is touching
/// and turned away from this step: moving into them before, out after.
fn bounced_off(s: &Headless, at: Vec2, radius: f32, before: Vec2, after: Vec2) -> Vec<Entity> {
    s.world()
        .query::<Brick>()
        .map(|(e, _)| e)
        .filter(|e| {
            let t = s.world().get::<Transform2D>(*e).expect("placed");
            let half = t.scale * 0.5;
            let closest = at.clamp(t.translation - half, t.translation + half);
            let away = at - closest;
            let gap = away.length();
            if gap >= radius + 0.03 || gap < 1e-6 {
                return false;
            }
            let normal = away / gap;
            before.dot(normal) < 0.0 && after.dot(normal) > 0.0
        })
        .collect()
}

/// Shoots the launched ball from `from` along `direction` for two seconds;
/// the bounces off bricks that left them standing.
fn shoot(from: Vec2, direction: Vec2) -> Vec<String> {
    let mut s = session();
    assert!(s.press("jump"));
    s.step(1, FRAME);
    s.release("jump");
    let e = ball(&s);
    let radius = radius(&s, e);
    let speed = s.world().get::<Ball>(e).expect("a ball").speed;
    s.world_mut()
        .get_mut::<Transform2D>(e)
        .expect("placed")
        .translation = from;
    s.world_mut()
        .get_mut::<RigidBody2D>(e)
        .expect("a body")
        .velocity = direction.normalize() * speed;
    let mut standing = Vec::new();
    let mut bounces: Vec<(u32, Vec<Entity>, String)> = Vec::new();
    for step in 0..120 {
        bounces.retain(|(at, bricks, what)| {
            if step < at + 3 {
                return true;
            }
            if bricks.iter().all(|b| s.world().get::<Brick>(*b).is_some()) {
                standing.push(what.clone());
            }
            false
        });
        let before = s.world().get::<RigidBody2D>(e).expect("a body").velocity;
        s.step(1, FRAME);
        let after = s.world().get::<RigidBody2D>(e).expect("a body").velocity;
        let at = s.world().get::<Transform2D>(e).expect("placed").translation;
        if at.y < 0.0 {
            break;
        }
        if before.normalize().dot(after.normalize()) < 0.99 {
            let bricks = bounced_off(&s, at, radius, before, after);
            if !bricks.is_empty() {
                bounces.push((
                    step,
                    bricks,
                    format!("step {step} at {at}: {before} -> {after}"),
                ));
            }
        }
    }
    standing
}

#[test]
fn every_bounce_off_a_brick_breaks_it() {
    let mut standing = Vec::new();
    for x in -20..=20 {
        let from = Vec2::new(x as f32 * 0.4, 0.3);
        for degrees in [30.0f32, 45.0, 60.0, 75.0, 90.0, 105.0, 120.0, 135.0, 150.0] {
            let direction = Vec2::from_angle(degrees.to_radians());
            for miss in shoot(from, direction) {
                standing.push(format!("from {from} at {degrees}°, {miss}"));
            }
        }
    }
    assert!(
        standing.is_empty(),
        "{} bounces left the brick standing:\n{}",
        standing.len(),
        standing.join("\n")
    );
}
