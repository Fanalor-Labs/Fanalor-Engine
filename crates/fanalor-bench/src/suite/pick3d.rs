//! Clicks on 3D surfaces (stage 178): a headless frame of a world of a
//! thousand pickable colliders and nothing else, timed twice.
//!
//! `pick3d/1000-colliders` moves the mouse between two of them each frame:
//! its ray through the camera, `query3d::ray_from_outside` among the
//! colliders, and an exit and an enter — checked each frame, a frame
//! without them fails the bench. `pick3d/1000-colliders-no-pointer` is the
//! same frame with no mouse on the screen: the rest of the frame, the
//! physics step's collider sync among it, and the pickables' patience
//! check. The pick is the difference between the two — the whole frame is
//! what is timed, as a headless session runs no part of one alone.

use fanalor_core::{App, Headless, PointerEventKind};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{Camera3D, Collider3D, Pickable, Transform3D};

use super::{Bench, Outcome};
use crate::harness::{iter, measure};

const FRAME: f32 = 1.0 / 60.0;
const SCREEN: Vec2 = Vec2::new(800.0, 600.0);
/// Colliders a side of the cube of them: a thousand.
const SIDE: i32 = 10;

pub(super) fn benches() -> Vec<Bench> {
    vec![
        Bench::new("pick3d/1000-colliders", 20.0, |config| {
            let mut session = world();
            // The shape cache built, the first enter given: not timed.
            session.input_mut().on_cursor_moved(SCREEN / 2.0);
            session.step(2, FRAME);
            if session.pointer_3d().hovered().count() != 1 {
                return Outcome::Failed("the cursor over the middle picks nothing".to_owned());
            }
            let mut left = false;
            let (mut frames, mut crossed) = (0u64, 0u64);
            let stats = measure(
                config,
                1,
                iter(|| {
                    left = !left;
                    let at = if left { 380.0 } else { 420.0 };
                    session.input_mut().on_cursor_moved(Vec2::new(at, 300.0));
                    session.step(1, FRAME);
                    let kinds: Vec<_> =
                        session.pointer_events_3d().iter().map(|e| e.kind).collect();
                    frames += 1;
                    crossed +=
                        u64::from(kinds == [PointerEventKind::Exit, PointerEventKind::Enter]);
                    kinds.len()
                }),
            );
            if crossed != frames {
                return Outcome::Failed(format!(
                    "{crossed} of {frames} frames gave an exit and an enter"
                ));
            }
            stats.into()
        }),
        Bench::new("pick3d/1000-colliders-no-pointer", 20.0, |config| {
            let mut session = world();
            session.step(2, FRAME);
            measure(
                config,
                1,
                iter(|| {
                    session.step(1, FRAME);
                    session.pointer_events_3d().len()
                }),
            )
            .into()
        }),
    ]
}

/// A camera 20 m back from a 10 × 10 × 10 block of 0.6 m pickable boxes a
/// metre apart.
fn world() -> Headless {
    let mut session = Headless::new(App::default())
        .with_screen(SCREEN)
        .unprofiled();
    let world = session.world_mut();
    let camera = world.spawn();
    world.insert(
        camera,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, 20.0)),
    );
    world.insert(camera, Camera3D::default());
    // One box on the camera's axis, its neighbours a metre either side.
    let half = (SIDE / 2) as f32;
    for x in 0..SIDE {
        for y in 0..SIDE {
            for z in 0..SIDE {
                let at = Vec3::new(x as f32 - half, y as f32 - half, -(z as f32));
                let cube = world.spawn();
                world.insert(cube, Transform3D::from_translation(at));
                world.insert(cube, Collider3D::cuboid(Vec3::splat(0.3)));
                world.insert(cube, Pickable);
            }
        }
    }
    session
}
