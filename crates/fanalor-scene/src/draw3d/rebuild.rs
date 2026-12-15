//! Rebuilding a draw list: the world's meshes and sprites — and those of
//! the worlds merged into it — gathered, culled against the view, sorted
//! and grouped.

use fanalor_ecs::World;
use fanalor_jobs::JobPool;
use fanalor_render::render3d::{Aabb3, View3D};

use super::warnings::Warnings;
use super::{cull, group, sprites, DrawList3D, Stores3D};
use crate::hierarchy::WorldTransforms3D;
use crate::mesh_instance3d::MeshInstance3D;

/// A world drawn among a list's own ([`DrawList3D::rebuild_merged`]):
/// another scene shown around the one being edited, greyed (stage 181).
/// Its meshes and sprites are culled, sorted, lit and shadowed with the
/// list's world's — by that world's lights, not its own — each multiplied
/// by `tint`; none is ever picked or outlined.
#[derive(Clone, Copy)]
pub struct Merged3D<'a> {
    /// The world drawn.
    pub world: &'a World,
    /// What each of its instances' colours is multiplied by, linear RGBA:
    /// `[0.5, 0.5, 0.5, 1.0]` draws it at half strength. Alpha below 1
    /// fades only a blended surface; an opaque one stays opaque.
    pub tint: [f32; 4],
}

impl DrawList3D {
    /// Rebuilds the list in place for `world` through `view`, against
    /// `stores`.
    pub fn rebuild_from(
        &mut self,
        world: &World,
        view: &View3D,
        stores: Stores3D<'_>,
        jobs: Option<&JobPool>,
    ) {
        self.rebuild_merged(world, &[], view, stores, jobs);
    }

    /// Rebuilds the list in place for `world` through `view`, against
    /// `stores`, with `merged`'s meshes and sprites among its own — each
    /// tinted, and marked in [`merged`](Self::merged) beside it.
    pub fn rebuild_merged(
        &mut self,
        world: &World,
        merged: &[Merged3D<'_>],
        view: &View3D,
        stores: Stores3D<'_>,
        jobs: Option<&JobPool>,
    ) {
        self.instances.clear();
        self.entities.clear();
        self.merged.clear();
        self.reach.clear();
        self.draws.clear();
        self.cast_shadows(None);
        self.culled = 0;
        self.candidates.clear();
        let drawn = |world: &World| {
            world.components::<MeshInstance3D>().is_some()
                || world.components::<crate::Sprite3D>().is_some()
        };
        if !drawn(world) && !merged.iter().any(|m| drawn(m.world)) {
            self.skins.clear();
            return;
        }
        let Stores3D {
            meshes,
            materials,
            images,
            atlases,
            target,
        } = stores;
        let hidden = target.zip(images);
        let inputs = sprites::SpriteInputs {
            images,
            atlases,
            target,
        };
        // Last rebuild's palettes, posed into again for their storage; the
        // sprite surfaces' slots, shared by every world gathered.
        self.spare_skins.append(&mut self.skins);
        self.sprite_slots.clear();
        let worlds =
            std::iter::once((world, None)).chain(merged.iter().map(|m| (m.world, Some(m.tint))));
        for (source, (world, tint)) in worlds.enumerate() {
            if self.warnings.len() <= source {
                self.warnings.resize_with(source + 1, Warnings::default);
            }
            let warned = &mut self.warnings[source];
            warned.sprites.begin();
            let first = self.candidates.len();
            // Where the frame draws them, between ticks when interpolated:
            // composed once for the meshes and the sprites.
            let transforms = WorldTransforms3D::drawn(world);
            cull::gather(
                (world, &transforms),
                meshes,
                (materials, hidden),
                &mut self.candidates,
                warned,
                (&mut self.skins, &mut self.spare_skins),
            );
            sprites::gather(
                world,
                &transforms,
                view,
                meshes,
                &inputs,
                (&mut self.candidates, &mut self.sprite_slots),
                &mut warned.sprites,
            );
            let Some(tint) = tint else {
                continue;
            };
            for candidate in &mut self.candidates[first..] {
                candidate.source = source as u32;
                for (channel, by) in candidate.tint.iter_mut().zip(tint) {
                    *channel *= by;
                }
            }
        }
        // A merged world gone since the last rebuild takes what was said
        // about it along.
        self.warnings.truncate(merged.len() + 1);
        cull::cull(&mut self.candidates, view, jobs);
        cull::report(&self.candidates, &mut self.warnings);
        self.culled = self
            .candidates
            .iter()
            .filter(|c| c.instance.is_none())
            .count();
        group::group(
            &self.candidates,
            &mut self.keys,
            &mut self.runs,
            &mut self.instances,
            (&mut self.entities, &mut self.merged),
            &mut self.reach,
            &mut self.draws,
        );
    }

    /// The world box around every mesh and sprite the last rebuild
    /// gathered, seen by its view or not — sprites as turned for that
    /// view — merged worlds' included; `None` when it gathered nothing
    /// finite. What a view framing a whole world is placed by.
    pub fn gathered_bounds(&self) -> Option<Aabb3> {
        self.candidates
            .iter()
            .map(|c| c.world_bounds)
            .filter(Aabb3::is_finite)
            .reduce(|a, b| Aabb3::new(a.min.min(b.min), a.max.max(b.max)))
    }
}
