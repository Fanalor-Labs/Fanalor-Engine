//! A pointer on UI panels in the 3D world (stage 179b): a headless frame
//! of 20 panels of 24 rects before the camera, timed twice.
//!
//! `ui/panels-20-pointed` moves the mouse between the buttons of two
//! panels each frame: its ray met against every panel's plane, the solid
//! colliders asked whether one stands in front, the nearest panel laid out
//! for the HUD's hit test, then again with the pointed one for the
//! controls — and a hover that moves from one button to the other, checked
//! each frame; a frame without it fails the bench.
//! `ui/panels-20-no-pointer` is the same frame with no mouse on the screen.
//! The pointer is the difference between the two — the whole frame is what
//! is timed, as a headless session runs no part of one alone.

use fanalor_core::{App, Headless};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::hierarchy::set_parent;
use fanalor_scene::{Camera3D, SceneId, Sprite2D, Transform3D, UiButton, UiPanel3D, UiRect};

use super::{Bench, Outcome};
use crate::harness::{iter, measure};

const FRAME: f32 = 1.0 / 60.0;
const SCREEN: Vec2 = Vec2::new(800.0, 600.0);
/// Panels in a 5 × 4 wall, and rects on each.
const COLUMNS: usize = 5;
const ROWS: usize = 4;
const RECTS: usize = 24;

pub(super) fn benches() -> Vec<Bench> {
    vec![
        Bench::new("ui/panels-20-pointed", 20.0, |config| {
            let (mut session, [a, b]) = wall();
            // Each button's middle on the screen.
            let at = [a, b].map(|(panel, _)| seen(&session, panel));
            session.input_mut().on_cursor_moved(at[0]);
            session.step(2, FRAME);
            if !session.controls().hovered(a.1) {
                return Outcome::Failed("the cursor over a button hovers nothing".to_owned());
            }
            let mut on_b = false;
            let (mut frames, mut moved) = (0u64, 0u64);
            let stats = measure(
                config,
                1,
                iter(|| {
                    on_b = !on_b;
                    let (to, from) = if on_b { (b, a) } else { (a, b) };
                    session.input_mut().on_cursor_moved(at[usize::from(on_b)]);
                    session.step(1, FRAME);
                    let controls = session.controls();
                    frames += 1;
                    let hovered = controls.hovered(to.1) && !controls.hovered(from.1);
                    moved += u64::from(hovered);
                    usize::from(hovered)
                }),
            );
            if moved != frames {
                return Outcome::Failed(format!(
                    "{moved} of {frames} frames moved the hover across"
                ));
            }
            stats.into()
        }),
        Bench::new("ui/panels-20-no-pointer", 20.0, |config| {
            let (mut session, _) = wall();
            session.step(2, FRAME);
            measure(
                config,
                1,
                iter(|| {
                    session.step(1, FRAME);
                    usize::from(session.controls().focused().is_some())
                }),
            )
            .into()
        }),
    ]
}

/// A camera 4 m back from a 5 × 4 wall of 1 × 0.5 m panels, each a
/// backdrop, a column of bars and a button in its middle; the two
/// middle-row panels either side of the camera's axis, and their buttons.
fn wall() -> (Headless, [(Entity, Entity); 2]) {
    let mut session = Headless::new(App::default())
        .with_screen(SCREEN)
        .unprofiled();
    let world = session.world_mut();
    let camera = world.spawn();
    world.insert(
        camera,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, 4.0)),
    );
    world.insert(camera, Camera3D::default());
    let mut pointed = Vec::new();
    for column in 0..COLUMNS {
        for row in 0..ROWS {
            let at = Vec3::new((column as f32 - 2.0) * 1.1, (row as f32 - 1.5) * 0.6, 0.0);
            let (panel, button) = panel(world, at);
            if row == 1 && (column == 1 || column == 2) {
                pointed.push((panel, button));
            }
        }
    }
    let pointed = [pointed[0], pointed[1]];
    (session, pointed)
}

/// A panel at `at`: a backdrop, `RECTS - 2` bars and a button.
fn panel(world: &mut World, at: Vec3) -> (Entity, Entity) {
    let panel = world.spawn();
    world.insert(panel, SceneId::new());
    world.insert(panel, Transform3D::from_translation(at));
    world.insert(panel, UiPanel3D::new(Vec2::new(1.0, 0.5)));
    let backdrop = element(world, UiRect::stretched(0.0), panel);
    world.insert(backdrop, Sprite2D::new([0.1, 0.1, 0.1, 0.9]));
    for row in 2..RECTS {
        let bar = element(
            world,
            UiRect::pinned(
                Vec2::ZERO,
                Vec2::new(8.0, 8.0 * row as f32),
                Vec2::new(100.0, 6.0),
            ),
            backdrop,
        );
        world.insert(bar, Sprite2D::new([row as f32 / 24.0, 0.5, 0.2, 1.0]));
    }
    let button = element(
        world,
        UiRect::pinned(Vec2::ZERO, Vec2::new(150.0, 80.0), Vec2::new(100.0, 40.0)),
        backdrop,
    );
    world.insert(button, Sprite2D::new([1.0; 4]));
    world.insert(button, UiButton::default());
    (panel, button)
}

fn element(world: &mut World, rect: UiRect, parent: Entity) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, rect);
    set_parent(world, entity, parent).expect("a fresh child of a fresh parent links");
    entity
}

/// Where `panel`'s middle — its button's — is seen on the screen.
fn seen(session: &Headless, panel: Entity) -> Vec2 {
    let world = session.world();
    let middle = world.get::<Transform3D>(panel).expect("placed").translation;
    Camera3D::default()
        .world_to_viewport(
            Transform3D::from_translation(Vec3::new(0.0, 0.0, 4.0)).matrix(),
            SCREEN,
            middle,
        )
        .expect("in front of the camera")
}
