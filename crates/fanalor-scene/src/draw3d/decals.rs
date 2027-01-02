//! Which decals a view lays, and which fall on what: every
//! [`Decal3D`] placed, the [`MAX_DECALS`] of the highest order kept and,
//! among equals, the most in the view's eye, and each opaque instance given
//! those of them that reach it.

use std::sync::atomic::{AtomicUsize, Ordering};

use fanalor_assets::Handle;
use fanalor_ecs::{Entity, World};
use fanalor_jobs::JobPool;
use fanalor_render::glam::{Affine3A, Mat3A, Vec3, Vec3A};
use fanalor_render::render3d::{
    Aabb3, DecalInstance3D, DecalRefused, DecalSets3D, Frustum, Instance3D, View3D,
    DECALS_PER_INSTANCE, MAX_DECALS,
};
use fanalor_render::Texture;

use super::group::Reach;
use super::sprite_warnings::{SpriteWarning, SpriteWarnings};
use super::sprites::SpriteInputs;
use super::{Merged3D, LIGHT_PARALLEL_FROM};
use crate::decal3d::{Decal3D, DecalMark3D};
use crate::hierarchy::WorldTransforms3D;

/// What the decals of a view left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CrowdedDecals3D {
    /// How many in view were past the [`MAX_DECALS`] one lays.
    pub dropped: usize,
    /// Meshes reached by more than [`DECALS_PER_INSTANCE`]: they take those
    /// of the highest order and, among equals, most in the view's eye, the
    /// rest left off them.
    pub meshes: usize,
    /// The most decals reaching one mesh.
    pub most: usize,
}

/// A decal a view might lay.
#[derive(Debug)]
struct Seen {
    decal: DecalInstance3D,
    /// The picture it shows, if it shows one.
    picture: Option<Handle<Texture>>,
    /// The layers that take it.
    layers: u32,
    /// What it is laid by, the last over the rest: its order, when it was
    /// left, then its world and entity, so two alike never swap.
    laid: (i32, u64, u32, u32),
    reach: BoxReach,
    /// How far it is from the view's eye's attention: of two of one order,
    /// the least is kept first.
    away: f32,
}

/// Where a decal's box reaches in the world.
#[derive(Debug, Clone, Copy)]
struct BoxReach {
    bounds: Aabb3,
    center: Vec3A,
    /// The box's half sides, in the world.
    half: Mat3A,
    /// The directions across its faces, of any length.
    across: Mat3A,
}

impl BoxReach {
    /// The box of `placement`, `size` within it; never one it flattens, as
    /// [`DecalInstance3D::new`] refuses it.
    fn new(placement: &Affine3A, size: Vec3) -> Self {
        let half = placement.matrix3 * Mat3A::from_diagonal(size * 0.5);
        let corner = Vec3::splat(0.5);
        let unit = Aabb3::new(-corner, corner);
        let placed = *placement * Affine3A::from_scale(size);
        Self {
            bounds: unit.transformed(&placed),
            center: placement.translation,
            half,
            across: Mat3A::from_cols(
                half.y_axis.cross(half.z_axis),
                half.z_axis.cross(half.x_axis),
                half.x_axis.cross(half.y_axis),
            ),
        }
    }

    /// Whether the box may touch `bounds`: false only when a side of one or
    /// of the other is between them.
    fn touches(&self, bounds: &Aabb3) -> bool {
        let apart = self.bounds.min.cmpgt(bounds.max) | self.bounds.max.cmplt(bounds.min);
        if apart.any() {
            return false;
        }
        let to = Vec3A::from(bounds.center()) - self.center;
        let extents = Vec3A::from(bounds.half_extents());
        let axes = [
            (self.across.x_axis, self.half.x_axis),
            (self.across.y_axis, self.half.y_axis),
            (self.across.z_axis, self.half.z_axis),
        ];
        // Only the half side across a face reaches along it: the other two
        // lie in it.
        axes.into_iter().all(|(across, half)| {
            to.dot(across).abs() <= half.dot(across).abs() + extents.dot(across.abs())
        })
    }

    /// How far it is from `view`'s attention: its distance, more for being
    /// off to a side — nothing for one around the eye. An orthographic
    /// view has no near and far: how far from its middle line alone.
    fn away_from(&self, view: &View3D) -> f32 {
        let center = Vec3::from(self.center);
        let to = center - view.eye;
        let depth = to.dot(view.forward);
        let radius = self.bounds.half_extents().length();
        if view.is_orthographic() {
            return (to - view.forward * depth).length() - radius;
        }
        let distance = to.length();
        // Divided by the cosine to the middle of the view; one behind the
        // eye that still reaches into view counts as at its edge.
        let facing = (depth / distance.max(f32::MIN_POSITIVE)).max(0.1);
        distance / facing - radius
    }
}

/// What a frame's decals are, for the renderer
/// ([`Decals3D`](fanalor_render::render3d::Decals3D)).
#[derive(Debug, Default)]
pub struct DecalList3D {
    /// The decals laid, in the order they are.
    pub decals: Vec<DecalInstance3D>,
    /// The pictures they show, by the index each names.
    pub pictures: Vec<Handle<Texture>>,
    /// Which decals each set of an instance's holds.
    pub sets: DecalSets3D,
    /// What was left out of them.
    pub crowded: CrowdedDecals3D,
    /// Those in view; kept for its storage.
    seen: Vec<Seen>,
    /// Those laid, the first to be kept first: where each is in `decals`, its
    /// layers and its reach.
    kept: Vec<(u32, u32, BoxReach)>,
    /// Each instance's; kept for its storage.
    masks: Vec<u64>,
}

impl DecalList3D {
    /// Forgets the last frame's, keeping the storage.
    pub(super) fn clear(&mut self) {
        self.decals.clear();
        self.pictures.clear();
        self.sets.clear();
        self.crowded = CrowdedDecals3D::default();
        self.seen.clear();
        self.kept.clear();
    }

    /// Adds the decals of `world` — the rebuild's `source`th — that
    /// `frustum` sees, standing where `transforms` draws them, tinted as
    /// `merging`'s world is. One whose picture is not loaded yet waits for
    /// it, and one showing the texture the camera draws into is left out.
    pub(super) fn gather(
        &mut self,
        (world, transforms, source): (&World, &WorldTransforms3D, u32),
        merging: Option<&Merged3D<'_>>,
        (view, frustum): (&View3D, &Frustum),
        inputs: &SpriteInputs<'_>,
        warned: &mut SpriteWarnings,
    ) {
        let tint = merging.map_or([1.0; 4], |m| m.tint);
        for (entity, decal) in world.query::<Decal3D>() {
            let opacity = decal.opacity_now() * tint[3];
            // A broken number draws as none of it, as the shader has it.
            if opacity.is_nan() || opacity <= 0.0 {
                continue;
            }
            let picture = match &decal.mark {
                DecalMark3D::Picture(path) => {
                    match inputs.images.and_then(|images| images.find(path)) {
                        Some(picture) if Some(picture) != inputs.target => Some(picture),
                        _ => continue,
                    }
                }
                _ => None,
            };
            let placement = transforms.drawn_in(world, entity);
            let made = DecalInstance3D::new(placement, decal.size, decal.shows(0));
            let mut made = match made {
                Ok(made) => made,
                Err(why) => {
                    warn(entity, why, warned);
                    continue;
                }
            };
            let reach = BoxReach::new(&placement, decal.size.abs());
            if !frustum.intersects(&reach.bounds) {
                continue;
            }
            let [r, g, b] = decal.color;
            made.color = [r * tint[0], g * tint[1], b * tint[2]];
            made.opacity = opacity;
            made.emission = decal.emission;
            made.normal_fade = decal.normal_fade;
            let (order, left) = decal.laid_by();
            self.seen.push(Seen {
                decal: made,
                picture,
                layers: decal.layers,
                laid: (order, left, source, entity.index()),
                away: reach.away_from(view),
                reach,
            });
        }
    }

    /// Keeps the [`MAX_DECALS`] of those gathered of the highest order and,
    /// among equals, most in the view's eye, in the order they are laid: what
    /// is to be over the rest is not what the rest push out.
    pub(super) fn choose(&mut self) {
        self.seen.sort_by(|a, b| {
            let by_order = b.laid.0.cmp(&a.laid.0);
            by_order.then(a.away.total_cmp(&b.away))
        });
        self.crowded.dropped = self.seen.len().saturating_sub(MAX_DECALS);
        self.seen.truncate(MAX_DECALS);
        let mut laid: Vec<usize> = (0..self.seen.len()).collect();
        laid.sort_by_key(|&at| self.seen[at].laid);
        let mut place = vec![0; laid.len()];
        for (to, &at) in laid.iter().enumerate() {
            place[at] = to as u32;
            let seen = &self.seen[at];
            let mut decal = seen.decal;
            if let Some(picture) = seen.picture {
                let known = self.pictures.iter().position(|p| *p == picture);
                let number = known.unwrap_or_else(|| {
                    self.pictures.push(picture);
                    self.pictures.len() - 1
                });
                decal.shows = fanalor_render::render3d::DecalShows3D::Picture(number as u32);
            }
            self.decals.push(decal);
        }
        let kept = self.seen.iter().zip(place);
        self.kept
            .extend(kept.map(|(seen, place)| (place, seen.layers, seen.reach)));
    }

    /// Gives each of `instances` its set: the first
    /// [`DECALS_PER_INSTANCE`] of those kept that touch its box and
    /// share a layer with it, both in `reach` beside it — across `jobs`
    /// when the pairs are many.
    pub(super) fn assign(
        &mut self,
        instances: &mut [Instance3D],
        reach: &[Reach],
        jobs: Option<&JobPool>,
    ) {
        if self.kept.is_empty() {
            return;
        }
        let (meshes, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let kept = &self.kept;
        let one = |at: usize, masks: &mut [u64]| {
            for (mask, mesh) in masks.iter_mut().zip(&reach[at..]) {
                let mut reached = 0;
                for (place, takes, decal) in kept {
                    if mesh.decal_layers & takes != 0 && decal.touches(&mesh.bounds) {
                        if reached < DECALS_PER_INSTANCE {
                            *mask |= 1 << place;
                        }
                        reached += 1;
                    }
                }
                if reached > DECALS_PER_INSTANCE {
                    meshes.fetch_add(1, Ordering::Relaxed);
                    most.fetch_max(reached, Ordering::Relaxed);
                }
            }
        };
        self.masks.clear();
        self.masks.resize(instances.len(), 0);
        match jobs {
            Some(jobs) if instances.len() * kept.len() >= LIGHT_PARALLEL_FROM => {
                jobs.for_each_chunk_mut(&mut self.masks, 256, one);
            }
            _ => one(0, &mut self.masks),
        }
        self.crowded.meshes = meshes.into_inner();
        self.crowded.most = most.into_inner();
        // Whole runs of a mesh's instances are often under the same.
        let mut last = (0, 0);
        for (at, instance) in instances.iter_mut().enumerate() {
            let mask = self.masks[at];
            if mask != last.0 {
                last = (mask, self.number_of(mask));
            }
            instance.set_decals(last.1);
        }
    }

    /// The number of the set of `mask`. A frame with more distinct sets
    /// than there is room for — over a thousand — leaves off the decals
    /// kept last until one there is, or none, is left.
    fn number_of(&mut self, mut mask: u64) -> u16 {
        loop {
            if let Some(number) = self.sets.number_of(mask) {
                return number;
            }
            let last = self.kept.iter().rev().find(|k| mask & 1 << k.0 != 0);
            mask &= last.map_or(0, |k| !(1 << k.0));
        }
    }
}

/// Says once why `entity`'s decal is not laid, if it is worth it: a box of
/// nothing is one that shrank to it.
fn warn(entity: Entity, why: DecalRefused, warned: &mut SpriteWarnings) {
    if why == DecalRefused::NotFinite && warned.first(entity, SpriteWarning::Decal) {
        log::warn!("{entity:?}'s 3D transform or its decal's size is not finite; it is not drawn");
    }
}
