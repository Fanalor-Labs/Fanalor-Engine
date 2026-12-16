//! What a panel's UI draws, folded to one number: the same number twice
//! is the same picture, so its texture is not drawn again.

use std::hash::{Hash, Hasher};

use fanalor_render::Primitives;

use crate::batch::SpriteBatch;

/// A digest of everything `batch` draws: its quads' and triangles'
/// corners, texture coordinates and colours, bit for bit, and its runs in
/// order — the textures they sample and where each starts and ends, which
/// is the draw order. Two batches with one digest draw one picture, as
/// long as the textures they name hold the same pixels; the caller
/// accounts for a texture whose pixels change under its handle.
pub fn digest(batch: &SpriteBatch) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let floats = |hasher: &mut std::collections::hash_map::DefaultHasher, values: &[f32]| {
        for value in values {
            value.to_bits().hash(hasher);
        }
    };
    batch.quads.len().hash(&mut hasher);
    for quad in &batch.quads {
        for pair in [
            quad.origin,
            quad.across,
            quad.down,
            quad.uv_origin,
            quad.uv_across,
            quad.uv_down,
        ] {
            floats(&mut hasher, &pair);
        }
        floats(&mut hasher, &quad.color);
    }
    batch.vertices.len().hash(&mut hasher);
    for vertex in &batch.vertices {
        floats(&mut hasher, &vertex.position);
        floats(&mut hasher, &vertex.color);
        floats(&mut hasher, &vertex.uv);
    }
    batch.indices.hash(&mut hasher);
    batch.ranges.len().hash(&mut hasher);
    for range in &batch.ranges {
        range.texture.hash(&mut hasher);
        range.normal.hash(&mut hasher);
        range.light_layers.hash(&mut hasher);
        range.material.hash(&mut hasher);
        match &range.primitives {
            Primitives::Triangles(span) => (0u8, span.start, span.end).hash(&mut hasher),
            Primitives::Quads(span) => (1u8, span.start, span.end).hash(&mut hasher),
        }
    }
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Vec2;

    use super::*;
    use crate::ui::mesh::batch;
    use crate::ui::{UiControls, UiLayout, UiPanel3D, UiRect};
    use crate::Sprite2D;

    fn panel_digest(world: &fanalor_ecs::World, panel: fanalor_ecs::Entity) -> u64 {
        let picture = world
            .get::<UiPanel3D>(panel)
            .and_then(|p| p.picture())
            .expect("drawable");
        let layout = UiLayout::panel(world, panel, picture.points);
        let sheets = crate::sprite::sheets::Sheets::default();
        digest(&batch(
            world,
            sheets,
            &layout,
            picture.scale,
            &UiControls::default(),
        ))
    }

    #[test]
    fn the_same_ui_digests_the_same_and_a_colour_or_a_move_does_not() {
        let mut world = fanalor_ecs::World::new();
        let panel = world.spawn();
        world.insert(panel, crate::SceneId::new());
        world.insert(panel, UiPanel3D::default());
        let rect = world.spawn();
        world.insert(rect, crate::SceneId::new());
        world.insert(
            rect,
            UiRect::pinned(Vec2::ZERO, Vec2::ZERO, Vec2::new(100.0, 50.0)),
        );
        world.insert(rect, Sprite2D::new([1.0, 0.0, 0.0, 1.0]));
        crate::hierarchy::set_parent(&mut world, rect, panel).expect("parents");
        let first = panel_digest(&world, panel);
        assert_eq!(panel_digest(&world, panel), first);
        world.get_mut::<Sprite2D>(rect).expect("a sprite").color[1] = 0.5;
        let recoloured = panel_digest(&world, panel);
        assert_ne!(recoloured, first);
        world.get_mut::<UiRect>(rect).expect("a rect").offset_min.x = 1.0;
        assert_ne!(panel_digest(&world, panel), recoloured);
    }
}
