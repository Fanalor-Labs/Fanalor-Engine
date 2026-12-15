//! The TV's 2D mini-game: a ball bouncing across a court between two
//! paddles that chase it, playing itself. Plain 2D entities, drawn by the
//! TV's `Camera2D` into the render texture the screen in the yard shows.
//! A click or a tap on the TV switches it on and off, on this screen only.

use fanalor_core::{MouseButton, PointerEvent3D, PointerEventKind};
use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Name, Transform2D};

use crate::{TvBall, TvPaddle};

/// How far in from the court's side edges a paddle stands.
const PADDLE_INSET: f32 = 0.4;

/// The TV's collider in the level's model (`UBX_TV_01`), marked
/// `Pickable` in the scene: what a click switches.
pub const COLLIDER: &str = "TV_01";

/// Whether this frame's pointer `events` switch the TV: a left click or a
/// tap on its collider — two in one frame switch it back.
pub fn switched(world: &World, events: &[PointerEvent3D]) -> bool {
    let clicks = events
        .iter()
        .filter(|e| e.kind == PointerEventKind::Click(MouseButton::Left))
        .filter(|e| {
            world
                .get::<Name>(e.entity)
                .is_some_and(|n| n.as_str() == COLLIDER)
        })
        .count();
    clicks % 2 == 1
}

/// Moves every ball by its velocity for `delta` seconds, bouncing it off
/// its court's edges, then every paddle up or down towards the ball
/// nearest it, no faster than its speed.
pub fn play(world: &mut World, delta: f32) {
    if !delta.is_finite() || delta <= 0.0 {
        return;
    }
    let balls: Vec<_> = world
        .query::<TvBall>()
        .map(|(entity, ball)| (entity, *ball))
        .collect();
    let mut placed = Vec::new();
    for (entity, mut ball) in balls {
        let Some(transform) = world.get_mut::<Transform2D>(entity) else {
            continue;
        };
        let (at, velocity) = bounce(transform.translation, ball, delta);
        transform.translation = at;
        ball.velocity = velocity;
        world.insert(entity, ball);
        placed.push((at, ball));
    }
    let paddles: Vec<_> = world
        .query::<TvPaddle>()
        .map(|(entity, paddle)| (entity, *paddle))
        .collect();
    for (entity, paddle) in paddles {
        let Some(transform) = world.get_mut::<Transform2D>(entity) else {
            continue;
        };
        let here = transform.translation;
        let Some((ball, court)) = placed
            .iter()
            .min_by(|a, b| a.0.distance(here).total_cmp(&b.0.distance(here)))
        else {
            continue;
        };
        let reach = (paddle.speed * delta).max(0.0);
        let y = here.y + (ball.y - here.y).clamp(-reach, reach);
        let side = if here.x < court.centre.x { -1.0 } else { 1.0 };
        transform.translation = Vec2::new(court.centre.x + side * (court.half.x - PADDLE_INSET), y);
    }
}

/// Where a ball at `at` is after `delta` seconds, and its velocity then:
/// reflected off each edge of its court it crossed, and put back inside.
fn bounce(at: Vec2, ball: TvBall, delta: f32) -> (Vec2, Vec2) {
    let mut at = at + ball.velocity * delta;
    let mut velocity = ball.velocity;
    let low = ball.centre - ball.half;
    let high = ball.centre + ball.half;
    for axis in 0..2 {
        if at[axis] < low[axis] {
            at[axis] = (2.0 * low[axis] - at[axis]).min(high[axis]);
            velocity[axis] = velocity[axis].abs();
        } else if at[axis] > high[axis] {
            at[axis] = (2.0 * high[axis] - at[axis]).max(low[axis]);
            velocity[axis] = -velocity[axis].abs();
        }
    }
    if !at.is_finite() {
        at = ball.centre;
    }
    (at, velocity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ball_bounces_off_the_court_and_stays_in_it() {
        let ball = TvBall {
            velocity: Vec2::new(3.0, -2.0),
            centre: Vec2::new(100.0, 0.0),
            half: Vec2::new(4.0, 2.0),
        };
        let (at, velocity) = bounce(Vec2::new(103.5, -1.5), ball, 0.5);
        // 1.5 right of 103.5 is 105, a unit past the edge at 104: back to
        // 103; a unit down from −1.5 is half a unit under −2: back to −1.5.
        assert!((at - Vec2::new(103.0, -1.5)).length() < 1e-5, "{at}");
        assert_eq!(velocity, Vec2::new(-3.0, 2.0));
        let mut world = World::new();
        let entity = world.spawn();
        world.insert(entity, Transform2D::from_translation(Vec2::new(100.0, 0.0)));
        world.insert(entity, ball);
        for _ in 0..600 {
            play(&mut world, 1.0 / 60.0);
            let at = world
                .get::<Transform2D>(entity)
                .expect("placed")
                .translation;
            assert!(
                (at - ball.centre).abs().cmple(ball.half + 1e-4).all(),
                "{at}"
            );
        }
    }

    #[test]
    fn a_paddle_chases_the_ball_at_its_edge_no_faster_than_its_speed() {
        let mut world = World::new();
        let ball = world.spawn();
        world.insert(ball, Transform2D::from_translation(Vec2::new(0.0, 2.0)));
        world.insert(
            ball,
            TvBall {
                velocity: Vec2::ZERO,
                centre: Vec2::ZERO,
                half: Vec2::new(4.0, 2.25),
            },
        );
        let paddle = world.spawn();
        world.insert(paddle, Transform2D::from_translation(Vec2::new(-3.0, 0.0)));
        world.insert(paddle, TvPaddle { speed: 1.0 });
        play(&mut world, 0.5);
        let at = world
            .get::<Transform2D>(paddle)
            .expect("placed")
            .translation;
        assert!((at - Vec2::new(-3.6, 0.5)).length() < 1e-5, "{at}");
    }
}
