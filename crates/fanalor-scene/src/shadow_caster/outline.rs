//! A shadow caster's outlines in the world: its polygon carried by its
//! transform, or its collider and a solid layer's generated boxes.

use std::collections::HashMap;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Mat3, Vec2};
use fanalor_render::Occluder;

use super::silhouette::{sprite_outlines, SpriteShapes};
use super::{CasterShape, ShadowCaster2D};
use crate::hierarchy::{drawn_local, world_matrix_2d, WorldTransforms2D};
use crate::tilemap::TileCollider;
use crate::{Collider2D, Tilemap, Transform2D};

/// Corners a circle collider's outline is cut into: the polygon stays
/// within half a percent of the radius of the true circle, so its shadow's
/// edge is off by less than that over the light's distance.
pub const CIRCLE_SIDES: usize = 32;

/// Every caster's outline in the world, for the frame's lights; polygons
/// carried by `transforms`, the world's composed matrices, and sprite
/// silhouettes read through `sprites` (none without it). A collider casts
/// from the pose `transforms` were composed from: drawn between ticks
/// ([`WorldTransforms2D::drawn`]) or stored
/// ([`WorldTransforms2D::from_world`]), so it agrees with the polygons.
pub fn occluders(
    world: &World,
    transforms: &WorldTransforms2D,
    sprites: Option<SpriteShapes<'_>>,
) -> Vec<Occluder> {
    let casters: Vec<(Entity, &ShadowCaster2D)> = world.query::<ShadowCaster2D>().collect();
    if casters.is_empty() {
        return Vec::new();
    }
    // Only looked through when some caster is a solid layer.
    let mut tile_boxes: HashMap<Entity, Vec<Entity>> = HashMap::new();
    if casters
        .iter()
        .any(|(entity, _)| is_solid_layer(world, *entity))
    {
        for (tile_box, mark) in world.query::<TileCollider>() {
            tile_boxes.entry(mark.layer).or_default().push(tile_box);
        }
    }
    let mut out = Vec::new();
    for (entity, caster) in casters {
        let matrix = || transforms.matrix(entity);
        let boxes = tile_boxes.get(&entity).map_or(&[][..], Vec::as_slice);
        let pose = Pose {
            drawn: transforms.is_drawn(),
            matrix,
        };
        outlines(world, entity, caster, pose, boxes, sprites, &mut out);
    }
    out
}

/// `entity`'s outlines, for drawing the one selected; nothing when it casts
/// no shadow. A sprite silhouette needs `sprites`. Placed by the stored
/// pose, as the editor's other overlays and shape handles are, never the
/// pose drawn between ticks.
pub fn outlines_of(
    world: &World,
    entity: Entity,
    sprites: Option<SpriteShapes<'_>>,
) -> Vec<Occluder> {
    let Some(caster) = world.get::<ShadowCaster2D>(entity) else {
        return Vec::new();
    };
    let boxes: Vec<Entity> = if is_solid_layer(world, entity) {
        world
            .query::<TileCollider>()
            .filter(|(_, mark)| mark.layer == entity)
            .map(|(tile_box, _)| tile_box)
            .collect()
    } else {
        Vec::new()
    };
    let mut out = Vec::new();
    let pose = Pose {
        drawn: false,
        matrix: || world_matrix_2d(world, entity),
    };
    outlines(world, entity, caster, pose, &boxes, sprites, &mut out);
    out
}

fn is_solid_layer(world: &World, entity: Entity) -> bool {
    world
        .get::<Tilemap>(entity)
        .is_some_and(|map| map.collision)
}

/// Which pose a caster's outlines are placed by: its composed `matrix`,
/// and whether that, and its collider with it, is the pose drawn between
/// ticks or the stored one.
struct Pose<M> {
    drawn: bool,
    matrix: M,
}

/// `caster`'s outlines into `out`: its polygon or its sprite's silhouette
/// carried by the `pose`'s matrix, or its collider and the layer's
/// generated `tile_boxes` placed by the same pose.
fn outlines(
    world: &World,
    entity: Entity,
    caster: &ShadowCaster2D,
    pose: Pose<impl FnOnce() -> Mat3>,
    tile_boxes: &[Entity],
    sprites: Option<SpriteShapes<'_>>,
    out: &mut Vec<Occluder>,
) {
    let outline = |points: Vec<Vec2>, closed: bool| Occluder {
        points,
        closed,
        self_shadow: caster.self_shadow,
        layers: caster.layers,
    };
    let Pose { drawn, matrix } = pose;
    match &caster.shape {
        CasterShape::Polygon { points, closed } => {
            let matrix = matrix();
            let placed = points.iter().map(|p| matrix.transform_point2(*p)).collect();
            out.push(outline(placed, *closed));
        }
        CasterShape::Sprite { alpha } => {
            if let Some(sprites) = sprites {
                out.extend(
                    sprite_outlines(world, entity, matrix(), *alpha, sprites)
                        .into_iter()
                        .map(|points| outline(points, true)),
                );
            }
        }
        CasterShape::Collider => {
            out.extend(
                std::iter::once(entity)
                    .chain(tile_boxes.iter().copied())
                    .filter_map(|shape| {
                        if drawn {
                            drawn_collider_outline(world, shape, CIRCLE_SIDES)
                        } else {
                            collider_outline(world, shape, CIRCLE_SIDES)
                        }
                    })
                    .map(|points| outline(points, true)),
            );
        }
    }
}

/// `entity`'s collider as a world-space outline, counter-clockwise, placed
/// by its own [`Transform2D`] as the physics places it, a full turn of any
/// round part cut into `sides`; `None` without one, or for a shape with no area.
pub(super) fn collider_outline(world: &World, entity: Entity, sides: usize) -> Option<Vec<Vec2>> {
    let collider = world.get::<Collider2D>(entity)?;
    let transform = world.get::<Transform2D>(entity)?;
    if collider.is_degenerate(transform) {
        return None;
    }
    Some(collider.outline(transform, sides))
}

/// [`collider_outline`] where the frame draws its entity: a body's
/// collider casts from the pose the body is drawn at between ticks
/// ([`crate::physics_interpolation`]), not from a tick ahead of it.
fn drawn_collider_outline(world: &World, entity: Entity, sides: usize) -> Option<Vec<Vec2>> {
    let collider = world.get::<Collider2D>(entity)?;
    let transform = drawn_local::<Transform2D>(world, entity)?;
    if collider.is_degenerate(&transform) {
        return None;
    }
    Some(collider.outline(&transform, sides))
}

#[cfg(test)]
mod tests;
