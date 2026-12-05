//! The skinned among a frame's mesh instances: each one's joint palette,
//! and its bounds from its posed joints.
//!
//! Every skinned instance has a palette of its own, so it is drawn alone —
//! never instanced with another (`group`). Its palette is made whether the
//! view sees it or not: a shadow cascade may.

use std::collections::HashSet;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Affine3A;
use fanalor_render::render3d::{Aabb3, JointPalette3D, SkinBounds3D};

use crate::hierarchy::WorldTransforms3D;
use crate::keyframes::target::Children;
use crate::skin3d::{joint_palette, skin_root, Skin3D};

/// Skins already warned about, so each is said once: a joint path that
/// names nothing, per entity and path; a skin refused, per entity.
#[derive(Debug, Default)]
pub(super) struct SkinWarnings {
    pub(super) missing: HashSet<(Entity, String)>,
    pub(super) refused: HashSet<Entity>,
}

/// One frame's posing: what joints are found and placed by, and the
/// palettes made, which the draws name by index.
pub(super) struct Posing<'a> {
    world: &'a World,
    transforms: &'a WorldTransforms3D,
    /// Every entity's children, made when the world has a skin.
    children: Option<Children>,
    palettes: &'a mut Vec<JointPalette3D>,
    warned: &'a mut SkinWarnings,
}

impl<'a> Posing<'a> {
    /// Posing `world`'s skins with `transforms`, into `palettes` (emptied).
    pub(super) fn new(
        world: &'a World,
        transforms: &'a WorldTransforms3D,
        palettes: &'a mut Vec<JointPalette3D>,
        warned: &'a mut SkinWarnings,
    ) -> Self {
        palettes.clear();
        let children = world.components::<Skin3D>().map(|_| Children::of(world));
        Self {
            world,
            transforms,
            children,
            palettes,
            warned,
        }
    }

    /// The palette `entity`'s mesh at `model` is drawn with, as an index
    /// into the palettes, and its bounds posed: `None` and `bounds` as
    /// they are for a mesh with no joint weights, an entity with no
    /// [`Skin3D`], or a skin refused (warned once, drawn unbent).
    pub(super) fn pose(
        &mut self,
        entity: Entity,
        model: Affine3A,
        skin_bounds: Option<&SkinBounds3D>,
        bounds: Aabb3,
    ) -> (Option<u32>, Aabb3) {
        let (Some(children), Some(skin_bounds)) = (&self.children, skin_bounds) else {
            return (None, bounds);
        };
        let Some(skin) = self.world.get::<Skin3D>(entity) else {
            return (None, bounds);
        };
        let world = self.world;
        let transforms = self.transforms;
        let missing = &mut self.warned.missing;
        let palette = joint_palette(
            skin_root(world, entity, skin),
            skin,
            model,
            &mut |root, path| children.resolve(world, root, path),
            &|joint| {
                transforms
                    .get(joint)
                    .unwrap_or_else(|| crate::hierarchy::drawn_matrix_3d(world, joint))
            },
            &mut |path| {
                if missing.insert((entity, path.to_owned())) {
                    log::warn!(
                        "{entity:?}'s skin names the joint {path:?}, which is not under its \
                         root ({} up); its vertices are held with the mesh",
                        skin.root
                    );
                }
            },
        );
        let mut palette = match palette {
            Ok(palette) => palette,
            Err(why) => {
                if self.warned.refused.insert(entity) {
                    log::warn!("{entity:?}'s skin is refused: {why}; its mesh is drawn unbent");
                }
                return (None, bounds);
            }
        };
        // Joints the mesh names past the skin's are held with the mesh,
        // and must not read the next skin's palette on the GPU.
        palette.pad_to(skin_bounds.joints_used());
        let posed = skin_bounds.posed(&palette).unwrap_or(bounds);
        self.palettes.push(palette);
        (Some(self.palettes.len() as u32 - 1), posed)
    }
}
