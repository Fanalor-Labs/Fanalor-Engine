//! An element kept over an entity in the world: a name tag, a health bar.

use std::collections::HashMap;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;

use super::rect::Rect;
use crate::camera::{CameraTarget, Viewport};
use crate::format::SceneRefs;
use crate::scene_id::SceneId;
use crate::{hierarchy, Camera2D, Camera3D, Transform3D};

/// Keeps its entity's [`UiRect`](super::UiRect) over `target`'s place on
/// the screen: the target's origin projected through the screen camera of
/// its own dimension — the highest-priority active [`Camera3D`] for a
/// target with a [`Transform3D`], the [`Camera2D`] otherwise — moved by
/// `offset` points. The rect is laid out as if its parent were that one
/// point: `UiRect::pinned((0, 0), (-50, -20), (100, 20))` is a 100 × 20 box
/// standing on it.
///
/// Taken off the screen, with everything under it, while the target is
/// behind the camera, missing, or — with `hide_offscreen` — outside the
/// camera's viewport. Godot's `unproject_position` and Unity's
/// `WorldToScreenPoint` written into a `Control` by a script, as a
/// component. A point above the target — a head — is a child entity
/// placed there and followed.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct UiFollow {
    /// What it follows, by identity; `None` follows nothing and shows
    /// nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<SceneId>,
    /// Points added to the projected point, y down.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub offset: Vec2,
    /// Hidden while the point is outside the camera's viewport, rather
    /// than drawn there, part off the screen.
    #[serde(default, skip_serializing_if = "is_no")]
    pub hide_offscreen: bool,
}

fn is_zero(v: &Vec2) -> bool {
    *v == Vec2::ZERO
}

fn is_no(b: &bool) -> bool {
    !*b
}

impl UiFollow {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "UiFollow";

    /// Following `target`, no offset, shown off screen.
    pub fn new(target: SceneId) -> Self {
        Self {
            target: Some(target),
            ..Self::default()
        }
    }
}

impl SceneRefs for UiFollow {
    fn remap(&mut self, map: &dyn Fn(SceneId) -> Option<SceneId>) {
        if let Some(id) = self.target {
            self.target = Some(map(id).unwrap_or(id));
        }
    }
}

/// What every [`UiFollow`] of one layout resolves against, found once per
/// layout rather than once per follower: the entities by identity.
pub(crate) struct Follows {
    /// Every entity by its [`SceneId`]: one pass, as
    /// [`resolve_parents`](crate::hierarchy::resolve_parents) makes, not
    /// a linear [`entity_with_id`](crate::format::entity_with_id) per
    /// follower.
    by_id: HashMap<SceneId, Entity>,
}

impl Follows {
    /// What `world`'s followers resolve against this frame.
    pub(crate) fn new(world: &World) -> Self {
        Self { by_id: ids(world) }
    }
}

/// Every entity of `world` by its [`SceneId`]; of two carrying one id,
/// the first, as [`entity_with_id`](crate::format::entity_with_id) finds.
fn ids(world: &World) -> HashMap<SceneId, Entity> {
    let mut by_id = HashMap::new();
    for (entity, id) in world.query::<SceneId>() {
        by_id.entry(*id).or_insert(entity);
    }
    by_id
}

/// Where `follow` puts its element's parent point on `screen` (points), or
/// `None` while it is taken off it; its target found in `follows`.
pub(crate) fn point(
    world: &World,
    follow: &UiFollow,
    screen: Rect,
    follows: &Follows,
) -> Option<Vec2> {
    let target = *follows.by_id.get(&follow.target?)?;
    let (at, inside) = if world.get::<Transform3D>(target).is_some() {
        let camera = screen_camera::<Camera3D>(world, |c| (c.active, c.priority))?;
        let lens = world.get::<Camera3D>(camera)?;
        let shot = viewport_rect(lens.viewport, screen);
        let placement = hierarchy::drawn_matrix_3d(world, camera);
        let origin = hierarchy::drawn_matrix_3d(world, target).translation.into();
        let local = lens.world_to_viewport(placement, shot.size(), origin)?;
        (shot.min + local, shot)
    } else {
        let camera = screen_camera::<Camera2D>(world, |c| (c.active, c.priority))?;
        let shot = viewport_rect(world.get::<Camera2D>(camera)?.viewport, screen);
        let size = shot.size();
        let view = crate::camera::view(world, camera, size.x / size.y.max(f32::MIN_POSITIVE))?;
        let origin = hierarchy::drawn_matrix_2d(world, target).z_axis.truncate();
        (shot.min + view.world_to_viewport(origin, size), shot)
    };
    if !at.is_finite() || (follow.hide_offscreen && !inside.contains(at)) {
        return None;
    }
    Some(at + follow.offset)
}

/// The highest-priority active camera of kind `C` drawing to the screen —
/// no [`CameraTarget`] — ties to the lowest entity index: what the frame
/// draws over everything else of its dimension. `of` reads whether a
/// camera is active and its priority.
fn screen_camera<C: 'static>(world: &World, of: impl Fn(&C) -> (bool, i32)) -> Option<Entity> {
    world
        .query::<C>()
        .filter(|(entity, camera)| of(camera).0 && world.get::<CameraTarget>(*entity).is_none())
        .min_by_key(|(entity, camera)| (-of(camera).1, entity.index()))
        .map(|(entity, _)| entity)
}

/// The part of `screen` a camera's `viewport` draws into, in points.
fn viewport_rect(viewport: Viewport, screen: Rect) -> Rect {
    let v = viewport.clamped();
    let size = screen.size();
    let min = screen.min + Vec2::new(v.x, v.y) * size;
    Rect::new(min, min + Vec2::new(v.width, v.height) * size)
}

#[cfg(test)]
mod tests;
