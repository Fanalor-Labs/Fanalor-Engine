//! Which sprites a view sees: each [`Sprite3D`] made a candidate quad —
//! `builtin:plane` placed, sized and turned for the view — through the
//! surface its texture, frame and modes make.

use std::collections::HashMap;

use fanalor_assets::{Atlases, BuiltinMesh, Handle, MeshPath, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{UVec2, Vec2};
use fanalor_render::render3d::{View3D, Winding};
use fanalor_render::Texture;

use super::cull::Candidate;
use super::sprite_warnings::{SpriteWarning, SpriteWarnings};
use super::surface::{DrawSurface3D, SpriteImages3D, SpriteSurface3D};
use crate::hierarchy::WorldTransforms3D;
use crate::sprite3d::{quad, Sprite3D};

/// Where a sprite candidate's surface slot starts: above every material
/// file's, so the two never share one.
const SPRITE_SLOTS: u32 = 1 << 31;

/// What gathering sprites reads besides the world and the view.
pub(super) struct SpriteInputs<'a> {
    pub images: Option<&'a dyn SpriteImages3D>,
    pub atlases: Option<&'a Atlases>,
    /// The render texture the camera draws into: a sprite showing it is
    /// left out.
    pub target: Option<Handle<Texture>>,
}

/// The frame's sprite surfaces, each with its slot in the draw order.
pub(super) type SpriteSlots = HashMap<SpriteSurface3D, u32>;

/// The image a sprite shows and the part of it, in texels and in UV.
struct Picture {
    texture: Option<Handle<Texture>>,
    texels: Option<UVec2>,
    uv: (Vec2, Vec2),
}

/// Appends a candidate for every sprite of `world` to `out`, placed by
/// `transforms` (the world's drawn ones) and turned for `view`. A sprite whose image is not loaded yet is left out this frame
/// (the frame's resolve loads it); one with a pixel size that draws
/// nothing, or a transform that is not finite, is left out and warned
/// about in `warned`, as is a frame past its atlas's last (drawn as the
/// placeholder): each once per entity while it holds. Its surfaces take
/// their slots in `slots`, which every world of one rebuild shares — so
/// two worlds' sprites of one surface draw together — and which the
/// rebuild empties, as it starts `warned`'s gather.
pub(super) fn gather(
    world: &World,
    transforms: &WorldTransforms3D,
    view: &View3D,
    meshes: &mut Meshes,
    inputs: &SpriteInputs<'_>,
    (out, slots): (&mut Vec<Candidate>, &mut SpriteSlots),
    warned: &mut SpriteWarnings,
) {
    if world.components::<Sprite3D>().is_none() {
        return;
    }
    let plane = meshes.resolve(&MeshPath::Builtin(BuiltinMesh::Plane));
    let Some(bounds) = meshes.bounds(plane.handle) else {
        return;
    };
    for (entity, sprite) in world.query::<Sprite3D>() {
        let Some(pixel_size) = sprite.usable_pixel_size() else {
            if warned.first(entity, SpriteWarning::PixelSize) {
                log::warn!(
                    "{entity:?}'s Sprite3D has a pixel size of {}, which draws nothing; it is \
                     not drawn",
                    sprite.pixel_size
                );
            }
            continue;
        };
        let placement = transforms
            .get(entity)
            .unwrap_or_else(|| crate::hierarchy::drawn_matrix_3d(world, entity));
        if !placement.is_finite() {
            if warned.first(entity, SpriteWarning::Transform) {
                log::warn!("{entity:?}'s 3D transform is not finite; its sprite is not drawn");
            }
            continue;
        }
        let Some(picture) = picture(entity, sprite, inputs, warned) else {
            continue;
        };
        if picture.texture.is_some() && picture.texture == inputs.target {
            continue;
        }
        let size = match picture.texels {
            Some(texels) => quad::quad_size(texels, pixel_size),
            None => Vec2::ONE,
        };
        let model = quad::model(placement, size, sprite.billboard, view);
        let surface = SpriteSurface3D::new(
            picture.texture,
            picture.uv,
            sprite.alpha,
            sprite.shaded,
            sprite.double_sided,
        );
        let next = SPRITE_SLOTS + slots.len() as u32;
        let slot = *slots.entry(surface).or_insert(next);
        out.push(Candidate {
            entity,
            source: 0,
            mesh: plane.handle,
            material: DrawSurface3D::Sprite(surface),
            slot,
            alpha: surface.alpha_class(),
            double_sided: sprite.double_sided,
            shader: 0,
            model,
            tint: sprite.color,
            light_layers: crate::light::default_light_layers(),
            cast_shadows: sprite.casts_shadows(),
            receive_shadows: true,
            skin: None,
            bounds,
            world_bounds: bounds,
            instance: None,
            refused: None,
            winding: Winding::of(&model),
            depth: 0.0,
        });
    }
}

/// What `sprite` shows: its texture (or its atlas's sheet) and its frame.
/// `None` while a named image is not loaded yet, or there is no store to
/// find it in.
fn picture(
    entity: Entity,
    sprite: &Sprite3D,
    inputs: &SpriteInputs<'_>,
    warned: &mut SpriteWarnings,
) -> Option<Picture> {
    let atlas = sprite
        .atlas
        .as_ref()
        .map(|path| {
            inputs
                .atlases
                .and_then(|atlases| atlases.try_get(atlases.by_path_handle(path)?))
        })
        .map(|atlas| (atlas, sprite.frame));
    let path = sprite.texture.as_ref().or_else(|| {
        atlas
            .and_then(|(atlas, _)| atlas)
            .and_then(|atlas| atlas.texture())
    });
    let whole = (Vec2::ZERO, Vec2::ONE);
    let Some(path) = path else {
        return Some(Picture {
            texture: None,
            texels: None,
            uv: whole,
        });
    };
    let images = inputs.images?;
    let texture = images.find(path)?;
    let size = images.size(texture);
    let Some((atlas, index)) = atlas else {
        return Some(Picture {
            texture: Some(texture),
            texels: size,
            uv: whole,
        });
    };
    // An atlas named but not loaded yet: next frame.
    let atlas = atlas?;
    let sheet = size.unwrap_or(atlas.sheet());
    let cut = atlas
        .frame(index)
        .and_then(|frame| Some((frame.size(), frame.uv(sheet)?)));
    match cut {
        Some((texels, (min, max))) => {
            let (min, max) = (Vec2::from(min), Vec2::from(max));
            Some(Picture {
                texture: Some(texture),
                texels: Some(texels),
                uv: (min, max - min),
            })
        }
        None => {
            if warned.first(entity, SpriteWarning::Frame) {
                log::warn!(
                    "{entity:?}'s Sprite3D names frame {index} of an atlas with {} frames; \
                     drawn as the placeholder",
                    atlas.len()
                );
            }
            let placeholder = images.placeholder();
            Some(Picture {
                texture: Some(placeholder),
                texels: images.size(placeholder),
                uv: whole,
            })
        }
    }
}
