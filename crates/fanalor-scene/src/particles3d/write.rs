//! An emitter's particles as the GPU draws them, seen through one view.

use fanalor_assets::Atlases;
use fanalor_render::glam::{Affine3A, Vec3};
use fanalor_render::render3d::{Aabb3, ParticleInstance3D, View3D};

use super::facing::Facing;
use super::{ParticleBlend3D, ParticleEmitter3D};
use crate::curve::Curve;
use crate::particles::over_life;

/// Where an emitter's particles stand in the view's world, and what their
/// colour is multiplied by.
pub(crate) struct Placed {
    /// From the space the particles are in to the view's world.
    pub place: Affine3A,
    /// A merged world's tint; white for the view's own.
    pub tint: [f32; 4],
}

impl Placed {
    /// How much larger a particle is drawn than its size: the scale of the
    /// widest axis, 1 for particles already in the world.
    fn scale(&self) -> f32 {
        let m = &self.place.matrix3;
        m.x_axis
            .length_squared()
            .max(m.y_axis.length_squared())
            .max(m.z_axis.length_squared())
            .sqrt()
    }
}

/// A box in the world around every particle of `emitter`, whichever way
/// they are turned: what it is culled by, and whose middle it is sorted
/// by. `None` with nothing alive.
pub(crate) fn bounds(emitter: &ParticleEmitter3D, placed: &Placed) -> Option<Aabb3> {
    let peak = |curve: Option<&Curve>| {
        curve.map_or(1.0, |curve| {
            let (lo, hi) = curve.range();
            lo.abs().max(hi.abs())
        })
    };
    let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    let mut fastest = 0.0f32;
    for particle in emitter.particles() {
        let at = placed.place.transform_point3(particle.position);
        min = min.min(at);
        max = max.max(at);
        fastest = fastest.max(particle.velocity.length_squared());
    }
    let size = emitter.size.0.max(emitter.size.1).max(0.0) * peak(emitter.size_curve.as_ref());
    let length = fastest.sqrt() * peak(emitter.speed_curve.as_ref()) * emitter.facing.stretch();
    // From the middle of a quad to a corner.
    let reach = (size * std::f32::consts::FRAC_1_SQRT_2 + length * 0.5) * placed.scale();
    let bounds = Aabb3 { min, max }.grown(reach);
    bounds.is_finite().then_some(bounds)
}

/// Appends an instance for each particle of `emitter` that shows anything
/// to `out`: sized, coloured, framed by how far through its life it is,
/// turned for `view` — farthest first where they blend by alpha. `keys` is
/// scratch, kept for its storage.
pub(crate) fn write(
    emitter: &ParticleEmitter3D,
    placed: &Placed,
    view: &View3D,
    atlases: Option<&Atlases>,
    keys: &mut Vec<u64>,
    out: &mut Vec<ParticleInstance3D>,
) {
    let particles = emitter.particles();
    keys.clear();
    if emitter.blend == ParticleBlend3D::Alpha {
        keys.extend(particles.iter().enumerate().map(|(at, particle)| {
            let depth = view.depth(placed.place.transform_point3(particle.position));
            u64::from(!in_order(depth)) << 32 | at as u64
        }));
        keys.sort_unstable();
    } else {
        // In any order: what adds its light has none.
        keys.extend(0..particles.len() as u64);
    }
    let writer = Writer {
        emitter,
        placed,
        facing: Facing::new(emitter.facing, view),
        scale: placed.scale(),
        frames: emitter
            .frames(atlases)
            .into_iter()
            .map(ParticleInstance3D::uv)
            .collect(),
        flags: if emitter.lit {
            ParticleInstance3D::LIT
        } else {
            0
        } | if emitter.texture.is_none() {
            ParticleInstance3D::ROUND
        } else {
            0
        } | ParticleInstance3D::soft(emitter.soft),
    };
    out.reserve(particles.len());
    out.extend(
        keys.iter()
            .filter_map(|&key| writer.instance(&particles[key as u32 as usize])),
    );
}

/// `depth`'s bits, ordered as the numbers are.
fn in_order(depth: f32) -> u32 {
    let bits = depth.to_bits();
    if bits >> 31 == 0 {
        bits | 1 << 31
    } else {
        !bits
    }
}

/// What the instances of one emitter share.
struct Writer<'a> {
    emitter: &'a ParticleEmitter3D,
    placed: &'a Placed,
    facing: Facing,
    scale: f32,
    /// The flipbook's frames; empty for the whole picture.
    frames: Vec<[u16; 4]>,
    flags: u32,
}

impl Writer<'_> {
    /// `particle`'s quad; `None` for one with no size or no colour left.
    fn instance(&self, particle: &super::Particle3D) -> Option<ParticleInstance3D> {
        let emitter = self.emitter;
        let t = particle.progress();
        let size = over_life::size(emitter.size, emitter.size_curve.as_ref(), t) * self.scale;
        let mut color = over_life::color(
            emitter.color_start,
            emitter.color_end,
            emitter.gradient.as_ref(),
            t,
        );
        color[3] *= over_life::factor(emitter.alpha_curve.as_ref(), t);
        for (channel, by) in color.iter_mut().zip(self.placed.tint) {
            // A number that is none adds nothing.
            *channel = (*channel * by).max(0.0);
        }
        if !(size > 0.0 && color[3] > 0.0) {
            return None;
        }
        let position = self.placed.place.transform_point3(particle.position);
        let velocity = if self.facing.follows_motion() {
            let speed = over_life::factor(emitter.speed_curve.as_ref(), t);
            self.placed.place.transform_vector3(particle.velocity) * speed
        } else {
            Vec3::ZERO
        };
        let (right, up) = self
            .facing
            .axes(position, velocity, particle.rotation, size * 0.5);
        let uv = match (&emitter.flipbook, self.frames.len()) {
            (Some(flipbook), count @ 1..) => {
                self.frames[flipbook.timing.index(particle.age, t, count)]
            }
            _ => ParticleInstance3D::WHOLE,
        };
        Some(ParticleInstance3D {
            position: position.to_array(),
            right: right.to_array(),
            up: up.to_array(),
            flags: self.flags,
            color,
            uv,
        })
    }
}
