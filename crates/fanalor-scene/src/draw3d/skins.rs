//! The skinned among a frame's mesh instances: each one's joint palette,
//! and its bounds from its posed joints.
//!
//! Every skinned instance has a palette of its own, so it is drawn alone —
//! never instanced with another (`group`). Its palette is made whether the
//! view sees it or not: a shadow cascade may.

use std::collections::{HashMap, HashSet};

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Affine3A;
use fanalor_render::render3d::{Aabb3, JointPalette3D, SkinBounds3D};

use crate::hierarchy::WorldTransforms3D;
use crate::keyframes::target::Children;
use crate::skin3d::{joint_palette_into, skin_root, Skin3D};

/// Skins already warned about, so each is said once: a joint path that
/// names nothing, per entity and path; a skin refused, per entity.
#[derive(Debug, Default)]
pub(super) struct SkinWarnings {
    pub(super) missing: HashMap<Entity, HashSet<String>>,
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
    /// Last frame's palettes, posed into again so their storage is kept.
    spare: &'a mut Vec<JointPalette3D>,
    warned: &'a mut SkinWarnings,
}

impl<'a> Posing<'a> {
    /// Posing `world`'s skins with `transforms`, appended to the first of
    /// `palettes`, from the storage of the second (last rebuild's, which
    /// the rebuild moved there before its first world).
    pub(super) fn new(
        world: &'a World,
        transforms: &'a WorldTransforms3D,
        (palettes, spare): (&'a mut Vec<JointPalette3D>, &'a mut Vec<JointPalette3D>),
        warned: &'a mut SkinWarnings,
    ) -> Self {
        let children = world
            .components::<Skin3D>()
            .filter(|skins| !skins.is_empty())
            .map(|_| Children::of(world));
        Self {
            world,
            transforms,
            children,
            palettes,
            spare,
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
        let mut palette = self.spare.pop().unwrap_or_default();
        let posed = joint_palette_into(
            &mut palette,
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
                let said = missing.entry(entity).or_default();
                // Looked up first: a joint missing every frame allocates
                // nothing after the first.
                if !said.contains(path) && said.insert(path.to_owned()) {
                    log::warn!(
                        "{entity:?}'s skin names the joint {path:?}, which is not under its \
                         root ({} up); its vertices are held with the mesh",
                        skin.root
                    );
                }
            },
        );
        if let Err(why) = posed {
            self.spare.push(palette);
            if self.warned.refused.insert(entity) {
                log::warn!("{entity:?}'s skin is refused: {why}; its mesh is drawn unbent");
            }
            return (None, bounds);
        }
        // Joints the mesh names past the skin's are held with the mesh,
        // and must not read the next skin's palette on the GPU.
        palette.pad_to(skin_bounds.joints_used());
        let posed = skin_bounds.posed(&palette).unwrap_or(bounds);
        self.palettes.push(palette);
        (Some(self.palettes.len() as u32 - 1), posed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_world_whose_skins_are_all_gone_indexes_no_children() {
        let mut world = World::new();
        let e = world.spawn();
        world.insert(e, Skin3D::default());
        let transforms = WorldTransforms3D::drawn(&world);
        let (mut palettes, mut spare, mut warned) = Default::default();
        let posing = Posing::new(
            &world,
            &transforms,
            (&mut palettes, &mut spare),
            &mut warned,
        );
        assert!(posing.children.is_some(), "a skin to pose");
        drop(posing);
        world.remove::<Skin3D>(e);
        assert!(world.components::<Skin3D>().is_some(), "its storage stays");
        let posing = Posing::new(
            &world,
            &transforms,
            (&mut palettes, &mut spare),
            &mut warned,
        );
        assert!(posing.children.is_none(), "nothing to pose: no index made");
    }
}
