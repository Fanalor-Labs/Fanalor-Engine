//! An element kept over an entity in the world: a name tag, a health bar.

use std::collections::HashMap;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;

use super::rect::Rect;
use crate::camera::{AnyShot, Viewport};
use crate::format::SceneRefs;
use crate::scene_id::SceneId;
use crate::{hierarchy, Camera2D, Camera3D, Transform3D};

/// Keeps its entity's [`UiRect`](super::UiRect) over `target`'s place on
/// the screen: the target's origin projected through the screen camera of
/// its own dimension — a [`Camera3D`] for a target with a [`Transform3D`],
/// a [`Camera2D`] otherwise; of the frame's screen shots of that
/// dimension, the one drawing the most of the screen, the one on top at a
/// tie (so not a picture-in-picture inset over it) — moved by `offset`
/// points. The rect is laid out as if its parent were that one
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
/// layout rather than once per follower: the entities by identity, and the
/// camera each dimension's targets are projected through.
pub(crate) struct Follows {
    /// Every entity by its [`SceneId`]: one pass, as
    /// [`resolve_parents`](crate::hierarchy::resolve_parents) makes, not
    /// a linear [`entity_with_id`](crate::format::entity_with_id) per
    /// follower.
    by_id: HashMap<SceneId, Entity>,
    /// The camera a target with a [`Transform3D`] is projected through.
    camera_3d: Option<Entity>,
    /// The camera any other target is projected through.
    camera_2d: Option<Entity>,
}

impl Follows {
    /// What `world`'s followers resolve against this frame.
    pub(crate) fn new(world: &World) -> Self {
        let screen = crate::camera::screen_shots(world);
        Self {
            by_id: ids(world),
            camera_3d: screen_camera(&screen, true),
            camera_2d: screen_camera(&screen, false),
        }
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
/// `None` while it is taken off it; its target and camera found in
/// `follows`.
pub(crate) fn point(
    world: &World,
    follow: &UiFollow,
    screen: Rect,
    follows: &Follows,
) -> Option<Vec2> {
    let target = *follows.by_id.get(&follow.target?)?;
    let (at, inside) = if world.get::<Transform3D>(target).is_some() {
        let camera = follows.camera_3d?;
        let lens = world.get::<Camera3D>(camera)?;
        let shot = viewport_rect(lens.viewport, screen);
        let placement = hierarchy::drawn_matrix_3d(world, camera);
        let origin = hierarchy::drawn_matrix_3d(world, target).translation.into();
        let local = lens.world_to_viewport(placement, shot.size(), origin)?;
        (shot.min + local, shot)
    } else {
        let camera = follows.camera_2d?;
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

/// The camera of one dimension (`is_3d`) a follower is projected through,
/// out of the frame's `screen` shots in draw order
/// ([`screen_shots`](crate::camera::screen_shots)): the one drawing the
/// most of the screen, the later — the one on top — at a tie. So a
/// full-screen camera under a picture-in-picture inset of higher priority
/// is the one followed, not the inset; of two full-screen cameras the one
/// the frame draws (it prunes the other); of a split screen's halves, the
/// one drawn last. A camera into a render texture is never among them.
fn screen_camera(screen: &[AnyShot], is_3d: bool) -> Option<Entity> {
    screen
        .iter()
        .filter(|shot| shot.is_3d() == is_3d)
        .max_by(|a, b| area(a.viewport()).total_cmp(&area(b.viewport())))
        .map(AnyShot::entity)
}

/// How much of the screen `viewport` covers, from 0 to 1.
fn area(viewport: Viewport) -> f32 {
    let v = viewport.clamped();
    v.width * v.height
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
