//! Which emitters a view sees: each [`ParticleEmitter3D`]'s particles
//! written for the view, and where among the blended draws they go.
//!
//! An emitter is no candidate: it has no mesh and no surface, and its
//! particles are one draw whatever their number. What it shares with the
//! blended surfaces is the order — back to front, by the middle of what it
//! draws.

use std::ops::Range;

use fanalor_assets::Handle;
use fanalor_ecs::World;
use fanalor_render::glam::Affine3A;
use fanalor_render::render3d::{Frustum, ParticleBlend3D, ParticleInstance3D, View3D};
use fanalor_render::Texture;

use super::group::{Key, Run};
use super::sprite_warnings::{SpriteWarning, SpriteWarnings};
use super::sprites::SpriteInputs;
use super::Merged3D;
use crate::hierarchy::WorldTransforms3D;
use crate::particles3d::{bounds, write, ParticleEmitter3D, Placed};

/// One emitter's draw: every particle of its range of
/// [`DrawList3D::particles`](super::DrawList3D::particles), in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmitterDraw3D {
    /// The image they show; `None` for the soft round dot.
    pub texture: Option<Handle<Texture>>,
    /// Whether each shows the image whole, from its smaller levels far
    /// away, rather than a frame of it.
    pub whole: bool,
    /// How they blend.
    pub blend: ParticleBlend3D,
    /// Which of the list's particles it draws.
    pub instances: Range<u32>,
    /// Which of the list's draws it is drawn just before: where its middle
    /// sorts among the blended; their count when it is the nearest.
    pub before: u32,
}

/// An emitter seen, not yet placed among the blended.
#[derive(Debug)]
pub(super) struct Seen {
    /// How far in front of the eye its middle is.
    pub depth: f32,
    /// Where it is among the blended keys: what the draws are split at.
    /// Filled by [`order`].
    pub key: usize,
    draw: EmitterDraw3D,
}

/// The view emitters are written for.
pub(super) struct Through<'a> {
    pub view: &'a View3D,
    pub frustum: &'a Frustum,
}

/// Writes the particles of every emitter of `world` that `through` sees
/// into `out` and its draw into `seen`. A local emitter stands where
/// `transforms` draws it; a world-space one's particles are where they are,
/// moved with `merging`'s world when it is a merged one, and tinted as
/// it is. One whose texture is not loaded yet is left out this frame, as
/// is one showing the texture the camera draws into. `keys` is scratch.
pub(super) fn gather(
    (world, transforms, merging): (&World, &WorldTransforms3D, Option<&Merged3D<'_>>),
    through: &Through<'_>,
    inputs: &SpriteInputs<'_>,
    (out, seen): (&mut Vec<ParticleInstance3D>, &mut Vec<Seen>),
    keys: &mut Vec<u64>,
    warned: &mut SpriteWarnings,
) {
    for (entity, emitter) in world.query::<ParticleEmitter3D>() {
        if emitter.particles().is_empty() {
            continue;
        }
        let texture = match &emitter.texture {
            None => None,
            Some(path) => match inputs.images.and_then(|images| images.find(path)) {
                Some(texture) if Some(texture) != inputs.target => Some(texture),
                _ => continue,
            },
        };
        let placed = Placed {
            place: if emitter.world_space {
                merging.map_or(Affine3A::IDENTITY, |m| m.placement)
            } else {
                transforms.drawn_in(world, entity)
            },
            tint: merging.map_or([1.0; 4], |m| m.tint),
        };
        if !placed.place.is_finite() {
            if warned.first(entity, SpriteWarning::EmitterTransform) {
                log::warn!("{entity:?}'s 3D transform is not finite; its particles are not drawn");
            }
            continue;
        }
        let Some(around) = bounds(emitter, &placed).filter(|b| through.frustum.intersects(b))
        else {
            continue;
        };
        let first = out.len() as u32;
        write(emitter, &placed, through.view, inputs.atlases, keys, out);
        let instances = first..out.len() as u32;
        if instances.is_empty() {
            continue;
        }
        seen.push(Seen {
            depth: through.view.depth(around.center()),
            key: 0,
            draw: EmitterDraw3D {
                texture,
                whole: emitter.shows_whole(),
                blend: emitter.blend,
                instances,
                before: 0,
            },
        });
    }
}

/// Orders `seen` back to front and finds each one's place among `keys`,
/// sorted, whose blended start at `blended`: before the first of those
/// that is nearer than it.
pub(super) fn order(seen: &mut [Seen], keys: &[Key], blended: usize) {
    // Stable: two at one depth keep the world's order from frame to frame.
    seen.sort_by(|a, b| b.depth.total_cmp(&a.depth));
    for emitter in seen {
        let farther = keys[blended..].partition_point(|key| key.2 >= emitter.depth);
        emitter.key = blended + farther;
    }
}

/// `seen`'s draws into `draws`, each before the first of `runs` — one
/// draw of the list each, in its order — that starts at the emitter's place
/// or after: a run starts at every emitter's.
pub(super) fn place(seen: &mut Vec<Seen>, runs: &[Run], draws: &mut Vec<EmitterDraw3D>) {
    draws.extend(seen.drain(..).map(|emitter| EmitterDraw3D {
        // The opaque runs, whatever their order, all start before it.
        before: runs.partition_point(|run| run.1 < emitter.key) as u32,
        ..emitter.draw
    }));
}
