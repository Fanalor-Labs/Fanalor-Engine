//! What a UI element is laid out on: the screen, or a panel in the 3D
//! world.

use fanalor_ecs::{Entity, World};

use super::panel3d::UiPanel3D;
use crate::hierarchy;

/// What a [`UiRect`](super::UiRect) element is laid out on and drawn into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiRoot {
    /// The screen: the HUD, drawn over every camera's picture.
    Screen,
    /// The [`UiPanel3D`] on this entity: drawn into its texture.
    Panel(Entity),
}

/// Whether `world` has a panel at all: with none, every element is the
/// screen's and nothing has to walk up to ask.
pub fn has_panels(world: &World) -> bool {
    world
        .components::<UiPanel3D>()
        .is_some_and(|panels| !panels.is_empty())
}

/// What `entity` is laid out on: the nearest [`UiPanel3D`] above it, else
/// the screen. A rect's parent rect is looked for below that panel only, so
/// a panel cuts its UI off from whatever is above it.
///
/// Walks up at most [`hierarchy::MAX_DEPTH`] parents, as
/// [`hierarchy::ancestors`] does, without gathering them: asked of every
/// element for every root each frame.
pub fn root_of(world: &World, entity: Entity) -> UiRoot {
    if !has_panels(world) {
        return UiRoot::Screen;
    }
    let mut cursor = entity;
    for _ in 0..hierarchy::MAX_DEPTH {
        let Some(above) = hierarchy::parent_of(world, cursor) else {
            break;
        };
        if world.get::<UiPanel3D>(above).is_some() {
            return UiRoot::Panel(above);
        }
        cursor = above;
    }
    UiRoot::Screen
}

/// Whether `entity` is a UI element on the screen — not under a panel,
/// and not a panel itself, whose own `UiRect` is no element.
pub fn on_screen(world: &World, entity: Entity) -> bool {
    !has_panels(world)
        || (world.get::<UiPanel3D>(entity).is_none() && root_of(world, entity) == UiRoot::Screen)
}
