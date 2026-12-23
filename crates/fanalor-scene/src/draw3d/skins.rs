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

use super::joints::SkinJoints;
use crate::hierarchy::WorldTransforms3D;
use crate::keyframes::target::Children;
use crate::skin3d::pose::palette_of_found;
use crate::skin3d::{skin_root, Skin3D};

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
    /// Whether the world has a skin to pose.
    skinned: bool,
    /// Every entity's children, made when a skin's joints are to be
    /// found again.
    children: Option<Children>,
    /// The skins' joints found in earlier rebuilds of this world.
    joints: &'a mut SkinJoints,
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
        (warned, joints): (&'a mut SkinWarnings, &'a mut SkinJoints),
    ) -> Self {
        let skinned = world
            .components::<Skin3D>()
            .is_some_and(|skins| !skins.is_empty());
        if skinned {
            joints.begin(world);
        } else {
            joints.clear();
        }
        Self {
            world,
            transforms,
            skinned,
            children: None,
            joints,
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
        let Some(skin_bounds) = skin_bounds.filter(|_| self.skinned) else {
            return (None, bounds);
        };
        let Some(skin) = self.world.get::<Skin3D>(entity) else {
            return (None, bounds);
        };
        let world = self.world;
        let transforms = self.transforms;
        let missing = &mut self.warned.missing;
        let children = &mut self.children;
        // Found again only when the skin or the hierarchy changed: walking
        // every path from the root, name by name, was most of a crowd's
        // frame (#250).
        let mut root = None;
        let found = self.joints.of(entity, skin, |path| {
            let root = *root.get_or_insert_with(|| skin_root(world, entity, skin));
            let children = children.get_or_insert_with(|| Children::of(world));
            children.resolve(world, root?, path)
        });
        let mut palette = self.spare.pop().unwrap_or_default();
        let posed = palette_of_found(
            &mut palette,
            skin,
            found.iter().copied(),
            model,
            &|joint| transforms.drawn_in(world, joint),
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
    fn a_world_whose_skins_are_all_gone_keeps_no_joints() {
        let mut world = World::new();
        let e = world.spawn();
        world.insert(e, Skin3D::default());
        let transforms = WorldTransforms3D::drawn(&world);
        let (mut palettes, mut spare, mut warned) = Default::default();
        let mut joints = SkinJoints::default();
        let posing = Posing::new(
            &world,
            &transforms,
            (&mut palettes, &mut spare),
            (&mut warned, &mut joints),
        );
        assert!(posing.skinned, "a skin to pose");
        assert!(posing.children.is_none(), "made only to find a joint");
        drop(posing);
        world.remove::<Skin3D>(e);
        assert!(world.components::<Skin3D>().is_some(), "its storage stays");
        let posing = Posing::new(
            &world,
            &transforms,
            (&mut palettes, &mut spare),
            (&mut warned, &mut joints),
        );
        assert!(!posing.skinned, "nothing to pose");
        drop(posing);
        assert!(joints.is_empty(), "nothing kept");
    }
}
