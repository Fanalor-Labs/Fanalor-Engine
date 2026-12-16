//! UI layout: a tree of rects and stacks resolved against the screen; and
//! the per-frame work of UI panels in the 3D world, laid out, batched and
//! hashed (stage 179a).

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::hierarchy::set_parent;
use fanalor_scene::sprite::sheets::Sheets;
use fanalor_scene::ui::panel3d::digest;
use fanalor_scene::ui::stack::Direction;
use fanalor_scene::{
    ui, SceneId, Sprite2D, Transform3D, UiControls, UiLayout, UiPanel3D, UiRect, UiStack,
};

use super::Bench;
use crate::harness::{iter, measure};

const SCREEN: Vec2 = Vec2::new(1280.0, 720.0);

/// Rows of the menu, and cells in each row.
const ROWS: usize = 50;
const CELLS: usize = 19;

/// UI panels in the 3D world, and rects on each.
const PANELS: usize = 20;
const PANEL_RECTS: usize = 24;

pub(super) fn benches() -> Vec<Bench> {
    vec![
        Bench::new("ui/layout/1k-elements", 15.0, |config| {
            let world = menu();
            measure(config, 1, iter(|| UiLayout::from_world(&world, SCREEN))).into()
        }),
        Bench::new("ui/panels-20", 15.0, |config| {
            let world = panels();
            let controls = UiControls::default();
            measure(config, 1, iter(|| panel_keys(&world, &controls))).into()
        }),
    ]
}

/// What a frame does for every panel before deciding whether to draw it
/// again: its UI laid out on its points, batched and digested. Their sum,
/// so nothing is optimised away.
fn panel_keys(world: &World, controls: &UiControls) -> u64 {
    let mut sum = 0u64;
    for (panel, settings) in world.query::<UiPanel3D>() {
        let Some(picture) = settings.picture() else {
            continue;
        };
        let layout = UiLayout::panel(world, panel, picture.points);
        let batch = ui::mesh::batch(world, Sheets::default(), &layout, picture.scale, controls);
        sum = sum.wrapping_add(digest(&batch));
    }
    sum
}

/// `PANELS` panels, 1 × 0.5 m at 400 pixels a metre, each a backdrop and
/// a column of `PANEL_RECTS - 1` coloured bars under it: 480 rects — a
/// level's signs and screens, an inventory on a wall.
fn panels() -> World {
    let mut world = World::new();
    for p in 0..PANELS {
        let panel = world.spawn();
        world.insert(panel, SceneId::new());
        world.insert(
            panel,
            Transform3D::from_translation(fanalor_render::glam::Vec3::new(p as f32, 0.0, 0.0)),
        );
        world.insert(panel, UiPanel3D::new(Vec2::new(1.0, 0.5)));
        let backdrop = element(&mut world, UiRect::stretched(0.0), Some(panel));
        world.insert(backdrop, Sprite2D::new([0.1, 0.1, 0.1, 0.9]));
        for row in 1..PANEL_RECTS {
            let bar = element(
                &mut world,
                UiRect::pinned(
                    Vec2::ZERO,
                    Vec2::new(8.0, 8.0 * row as f32),
                    Vec2::new(380.0, 6.0),
                ),
                Some(backdrop),
            );
            world.insert(bar, Sprite2D::new([row as f32 / 24.0, 0.5, 0.2, 1.0]));
        }
    }
    world
}

fn element(world: &mut World, rect: UiRect, parent: Option<Entity>) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, rect);
    if let Some(parent) = parent {
        set_parent(world, entity, parent).expect("a fresh child of a fresh parent links");
    }
    entity
}

/// A screen-filling column of `ROWS` rows, each a row stack of `CELLS`
/// cells: 1 001 elements, every one placed by a stack — an inventory, a
/// level select, a settings page.
fn menu() -> World {
    let mut world = World::new();
    let root = element(&mut world, UiRect::stretched(0.0), None);
    world.insert(root, UiStack::default());
    for _ in 0..ROWS {
        let row = element(
            &mut world,
            UiRect::pinned(Vec2::ZERO, Vec2::ZERO, Vec2::new(0.0, 12.0)),
            Some(root),
        );
        world.insert(
            row,
            UiStack {
                direction: Direction::Row,
                spacing: 2.0,
                ..UiStack::default()
            },
        );
        for _ in 0..CELLS {
            element(
                &mut world,
                UiRect::pinned(Vec2::ZERO, Vec2::ZERO, Vec2::new(40.0, 0.0)),
                Some(row),
            );
        }
    }
    world
}
