//! Rebuilding a draw list: the world's meshes and sprites — and those of
//! the worlds merged into it — gathered, culled against the view, sorted
//! and grouped.

use fanalor_ecs::World;
use fanalor_jobs::JobPool;
use fanalor_render::glam::Affine3A;
use fanalor_render::render3d::{Aabb3, View3D};

use super::per_world::PerWorld;
use super::{cull, emitters, group, panels, sprites, DrawList3D, Stores3D};
use crate::hierarchy::WorldTransforms3D;
use crate::mesh_instance3d::MeshInstance3D;

/// A world drawn among a list's own ([`DrawList3D::rebuild_merged`]):
/// another scene shown around the one being edited, greyed (stage 181).
/// Its meshes and sprites are culled, sorted, lit and shadowed with the
/// list's world's — by that world's lights, not its own — each multiplied
/// by `tint` and placed by `placement`; none is ever picked or outlined.
///
/// Non-exhaustive, so a field can be added in a 0.6.x patch: made by
/// [`new`](Self::new) and its setters, never a struct literal outside
/// this crate:
///
/// ```compile_fail
/// use fanalor_ecs::World;
/// use fanalor_scene::draw3d::Merged3D;
///
/// let world = World::new();
/// let merged = Merged3D {
///     world: &world,
///     key: 1,
///     tint: [1.0; 4],
///     placement: fanalor_render::glam::Affine3A::IDENTITY,
/// };
/// ```
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Merged3D<'a> {
    /// The world drawn.
    pub world: &'a World,
    /// What tells this world apart from the others merged, rebuild after
    /// rebuild — a side world's id: what is said about its broken
    /// entities is kept under it, so it is said once however many other
    /// lists are rebuilt meanwhile. Distinct among a rebuild's worlds.
    pub key: u64,
    /// What each of its instances' colours is multiplied by, in linear
    /// light, RGBA: `[0.5, 0.5, 0.5, 1.0]` halves the light it gives —
    /// about 73 % of the brightness on an sRGB screen, not half. Alpha
    /// below 1 fades only a blended surface; an opaque one stays opaque.
    pub tint: [f32; 4],
    /// Where the whole world stands in the list's world: each entity's
    /// matrix is moved by it, as by a parent's — the identity, the
    /// default, draws it where it was authored.
    pub placement: Affine3A,
}

impl<'a> Merged3D<'a> {
    /// `world`, told apart by `key`, drawn as it is — untinted, where it
    /// was authored.
    pub fn new(world: &'a World, key: u64) -> Self {
        Self {
            world,
            key,
            tint: [1.0; 4],
            placement: Affine3A::IDENTITY,
        }
    }

    /// The same, its colours multiplied by `tint` (see
    /// [`tint`](Self::tint)).
    pub fn with_tint(mut self, tint: [f32; 4]) -> Self {
        self.tint = tint;
        self
    }

    /// The same, standing at `placement` in the list's world (see
    /// [`placement`](Self::placement)).
    pub fn with_placement(mut self, placement: Affine3A) -> Self {
        self.placement = placement;
        self
    }
}

impl std::fmt::Debug for Merged3D<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Merged3D")
            .field("entities", &self.world.entity_count())
            .field("key", &self.key)
            .field("tint", &self.tint)
            .field("placement", &self.placement)
            .finish()
    }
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
    /// `stores`, with `merged`'s meshes, sprites, particles and decals among its own
    /// — each tinted, and marked in [`merged`](Self::merged) beside it.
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
        self.decals.clear();
        self.draws.clear();
        self.particles.clear();
        self.particle_draws.clear();
        self.emitters.clear();
        self.cast_shadows(None);
        self.clear_lamps();
        self.culled = 0;
        self.candidates.clear();
        let drawn = |world: &World| {
            world.components::<MeshInstance3D>().is_some()
                || world.components::<crate::Sprite3D>().is_some()
                || world.components::<crate::ParticleEmitter3D>().is_some()
        };
        if !drawn(world)
            && !crate::ui::root::has_panels(world)
            && !merged.iter().any(|m| drawn(m.world))
        {
            self.skins.clear();
            // As below: worlds no longer merged are let go.
            if !merged.is_empty() {
                self.merged_worlds
                    .retain(|key, _| merged.iter().any(|m| m.key == *key));
            }
            return;
        }
        let Stores3D {
            meshes,
            materials,
            images,
            atlases,
            target,
            panels,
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
        let frustum = view.frustum();
        let through = emitters::Through {
            view,
            frustum: &frustum,
        };
        // What is kept about each world, by its place among them: the
        // list's own, then each merged world's, found by its key.
        let mut kept = std::mem::take(&mut self.worlds);
        kept.clear();
        kept.push(std::mem::take(&mut self.own));
        kept.extend(
            merged
                .iter()
                .map(|m| self.merged_worlds.remove(&m.key).unwrap_or_default()),
        );
        let worlds =
            std::iter::once((world, None)).chain(merged.iter().map(|m| (m.world, Some(m))));
        for (source, ((world, merging), state)) in worlds.zip(kept.iter_mut()).enumerate() {
            let PerWorld { warned, joints } = state;
            warned.sprites.begin();
            let first = self.candidates.len();
            // Where the frame draws them, between ticks when interpolated:
            // composed once for the meshes and the sprites — a merged
            // world's moved to where it stands.
            let transforms = WorldTransforms3D::drawn(world);
            let transforms = match merging {
                Some(m) => transforms.placed(m.placement),
                None => transforms,
            };
            cull::gather(
                (world, &transforms),
                meshes,
                (materials, hidden),
                &mut self.candidates,
                (warned, joints),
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
            emitters::gather(
                (world, &transforms, merging),
                &through,
                &inputs,
                (&mut self.particles, &mut self.emitters),
                &mut self.particle_keys,
                &mut warned.sprites,
            );
            self.decals.gather(
                (world, &transforms, source as u32),
                merging,
                (view, &frustum),
                &inputs,
                &mut warned.sprites,
            );
            let Some(merging) = merging else {
                // A UI panel only in the list's own world: its picture is
                // drawn from that world's UI.
                panels::gather(
                    (world, &transforms),
                    view,
                    meshes,
                    panels,
                    (&mut self.candidates, &mut self.sprite_slots),
                    &mut warned.sprites,
                );
                continue;
            };
            for candidate in &mut self.candidates[first..] {
                candidate.source = source as u32;
                for (channel, by) in candidate.tint.iter_mut().zip(merging.tint) {
                    *channel *= by;
                }
            }
        }
        cull::cull(&mut self.candidates, view, jobs);
        cull::report(&self.candidates, &mut kept);
        // Kept by key: a rebuild that merges nothing — a camera's shot in
        // the same frame — keeps what was said about the view's merged
        // worlds; one that merges some lets go of the worlds it no longer
        // does.
        let mut back = kept.drain(..);
        self.own = back.next().unwrap_or_default();
        if !merged.is_empty() {
            self.merged_worlds.clear();
        }
        self.merged_worlds
            .extend(merged.iter().map(|m| m.key).zip(back));
        self.worlds = kept;
        self.culled = self
            .candidates
            .iter()
            .filter(|c| c.instance.is_none())
            .count();
        group::group(
            &self.candidates,
            (&mut self.keys, &mut self.runs),
            &mut self.instances,
            (&mut self.entities, &mut self.merged),
            &mut self.reach,
            &mut self.draws,
            (&mut self.emitters, &mut self.particle_draws),
        );
        self.decals.choose();
        self.decals.assign(&mut self.instances, &self.reach, jobs);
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
