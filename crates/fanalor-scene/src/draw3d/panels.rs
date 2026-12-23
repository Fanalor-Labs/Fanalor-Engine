//! Which UI panels a view sees: each [`UiPanel3D`] whose UI was drawn
//! into a texture this frame made a candidate quad — `builtin:plane`
//! placed and sized as a sprite's is — through the surface its texture
//! and modes make.

use fanalor_assets::{BuiltinMesh, Handle, MeshPath, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_render::render3d::{View3D, Winding};
use fanalor_render::Texture;

use super::cull::Candidate;
use super::sprite_warnings::{SpriteWarning, SpriteWarnings};
use super::sprites::{SpriteSlots, SPRITE_SLOTS};
use super::surface::{DrawSurface3D, SpriteSurface3D};
use crate::hierarchy::WorldTransforms3D;
use crate::sprite3d::{quad, Billboard3D};
use crate::ui::UiPanel3D;

/// Where a panel's UI was drawn this frame: the engine's textures, made
/// and drawn before the frame's shots, or a test's stand-in.
pub trait PanelPictures3D {
    /// The texture `panel`'s UI is drawn into, `None` while it has none —
    /// a size that makes no picture, or not drawn yet.
    fn picture(&self, panel: Entity) -> Option<Handle<Texture>>;
}

/// Appends a candidate for every panel of `world` that `pictures` holds a
/// texture of to `out`, its surface given a slot in `slots` after the
/// sprites'; placed by `transforms`. One with a transform that is not
/// finite is left out and warned about in `warned`, once while it holds.
pub(super) fn gather(
    (world, transforms): (&World, &WorldTransforms3D),
    view: &View3D,
    meshes: &mut Meshes,
    pictures: Option<&dyn PanelPictures3D>,
    (out, slots): (&mut Vec<Candidate>, &mut SpriteSlots),
    warned: &mut SpriteWarnings,
) {
    let Some(pictures) = pictures else {
        return;
    };
    if !crate::ui::root::has_panels(world) {
        return;
    }
    let plane = meshes.resolve(&MeshPath::Builtin(BuiltinMesh::Plane));
    let Some(bounds) = meshes.bounds(plane.handle) else {
        return;
    };
    for (entity, panel) in world.query::<UiPanel3D>() {
        let Some(texture) = pictures.picture(entity) else {
            continue;
        };
        let placement = transforms
            .get(entity)
            .unwrap_or_else(|| crate::hierarchy::drawn_matrix_3d(world, entity));
        if !placement.is_finite() {
            if warned.first(entity, SpriteWarning::PanelTransform) {
                log::warn!("{entity:?}'s 3D transform is not finite; its UI panel is not drawn");
            }
            continue;
        }
        let model = quad::model(placement, panel.size, Billboard3D::None, view);
        let surface = SpriteSurface3D::new(
            Some(texture),
            (Vec2::ZERO, Vec2::ONE),
            panel.alpha,
            !panel.unlit,
            panel.double_sided,
        );
        let next = SPRITE_SLOTS + slots.len() as u32;
        let slot = *slots.entry(surface).or_insert(next);
        out.push(Candidate {
            entity,
            // The list's own world's: a panel is never merged.
            source: 0,
            mesh: plane.handle,
            material: DrawSurface3D::Sprite(surface),
            slot,
            alpha: surface.alpha_class(),
            double_sided: panel.double_sided,
            shader: 0,
            model,
            tint: [1.0; 4],
            light_layers: crate::light::default_light_layers(),
            cast_shadows: panel.casts_shadows(),
            receive_shadows: true,
            skin: None,
            bounds,
            margin: 0.0,
            world_bounds: bounds,
            instance: None,
            refused: None,
            winding: Winding::of(&model),
            depth: 0.0,
        });
    }
}
