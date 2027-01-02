//! Particle emitters in the 3D world: fire, smoke, dust, sparks — many
//! short-lived quads from one component.
//!
//! The 3D twin of [`particles`](crate::particles), beside it and not 2D's
//! with a third axis: `Vec3`s, a facing of its own (toward the camera, flat
//! on the ground, drawn out along the motion) and depth in place of a sort
//! order. What both share has no dimension: the births owed, what a
//! particle is over its life, the curves, the gradient and the flipbook.
//!
//! Simulated on the CPU on every backend, and drawn in one instanced draw
//! an emitter, sorted among the blended surfaces by the middle of its
//! particles ([`draw3d`](crate::draw3d)). Unity's `ParticleSystem` and
//! Godot's `CPUParticles3D` cover the same ground.

mod emit;
mod facing;
mod motion;
mod particle;
pub mod presets;
mod resolve;
mod shape;
mod simulate;
mod write;

use fanalor_assets::{AssetPath, Atlases};
use fanalor_render::glam::Vec3;
pub use fanalor_render::render3d::ParticleBlend3D;
use fanalor_render::render3d::ParticlePicture3D;
use fanalor_render::texture::TextureUse;
use serde::{Deserialize, Serialize};

use crate::curve::Curve;
use crate::gradient::Gradient;
use crate::particles::Flipbook;

pub use facing::ParticleFacing3D;
pub use particle::{Particle3D, Particles3D};
pub use resolve::resolve_world;
pub use shape::EmitShape3D;
pub use simulate::{advance, advance_where};
pub(crate) use write::{bounds, write, Placed};

/// Emits particles from its entity's place in the 3D world.
///
/// A field a file leaves out is its default: `()` is a small fountain of
/// soft white dots.
///
/// ```
/// use fanalor_scene::particles3d::{ParticleBlend3D, ParticleEmitter3D};
///
/// // A spell's flash: forty at once, then gone with its entity.
/// let mut flash = ParticleEmitter3D {
///     emitting: false,
///     one_shot: true,
///     spread: std::f32::consts::TAU,
///     blend: ParticleBlend3D::Additive,
///     ..ParticleEmitter3D::default()
/// };
/// flash.burst(40);
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParticleEmitter3D {
    /// Whether the continuous `rate` is on. Bursts fire either way.
    pub emitting: bool,
    /// Particles per second while emitting.
    pub rate: f32,
    /// The most alive at once; further births wait for deaths. Never over
    /// [`MAX_PARTICLES`](crate::particles::MAX_PARTICLES).
    pub max_particles: u32,
    /// Seconds each particle lives, picked between the two.
    pub lifetime: (f32, f32),
    /// Starting speed in metres per second, picked between the two.
    pub speed: (f32, f32),
    /// Which way they leave, in the emitter's space: +Y, up, by default.
    /// Its length says nothing but at none: `(0, 0, 0)` is **outward**, each
    /// away from the emitter's origin through where it was born — a ring of
    /// dust spreading, a cone's sides.
    pub direction: Vec3,
    /// The full width of the cone they leave in round `direction`, in
    /// radians: `0` is a line, `2π` every way.
    pub spread: f32,
    /// Metres per second squared, every particle, every frame — gravity, or
    /// a rising drift for smoke. In the space the particles are in: the
    /// world's for a [`world_space`](Self::world_space) emitter.
    pub acceleration: Vec3,
    /// How much of its velocity a particle loses to the air, per second:
    /// `1` leaves it about a third after a second, `0` all of it. What it
    /// falls or rises at in the end is `acceleration / drag`.
    #[serde(skip_serializing_if = "is_zero")]
    pub drag: f32,
    /// Where round the emitter particles are born. A point by default.
    #[serde(skip_serializing_if = "EmitShape3D::is_point")]
    pub shape: EmitShape3D,
    /// Side of a particle's square at birth and at death, in metres.
    pub size: (f32, f32),
    /// What the size is multiplied by over a life, `t` from `0` at birth to
    /// `1` at death. `None` changes nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_curve: Option<Curve>,
    /// What the distance a particle covers is multiplied by over its life:
    /// `1` is its velocity, `0` holds it still. `None` changes nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_curve: Option<Curve>,
    /// Linear RGBA at birth. Past 1 it glows, where the camera has bloom.
    pub color_start: [f32; 4],
    /// The colour at death. Fading to an alpha of zero is how a particle
    /// disappears rather than blinking out.
    pub color_end: [f32; 4],
    /// The colour over a life, in place of `color_start` to `color_end`
    /// when it has a stop.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gradient: Option<Gradient>,
    /// What the alpha is multiplied by over a life. `None` changes nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha_curve: Option<Curve>,
    /// A newborn's angle in its quad's plane, in radians, picked between
    /// the two. Unused along the motion.
    #[serde(skip_serializing_if = "is_zero_range")]
    pub rotation: (f32, f32),
    /// A newborn's spin, in radians per second, picked between the two.
    #[serde(skip_serializing_if = "is_zero_range")]
    pub angular_velocity: (f32, f32),
    /// The image every particle draws, by path: smoothly, whatever filter
    /// the project gives 2D, and far away from its smaller levels, as a
    /// [`Sprite3D`](crate::Sprite3D) does. `None` is a soft round dot, full
    /// in the middle and nothing at the edge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub texture: Option<AssetPath>,
    /// Frames of an atlas each particle steps through, drawn from
    /// `texture`, which then has no smaller levels: they would mix the
    /// frames. `None` draws the whole texture.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flipbook: Option<Flipbook>,
    /// Which way each particle's quad is turned: toward the camera by
    /// default.
    #[serde(skip_serializing_if = "ParticleFacing3D::is_camera")]
    pub facing: ParticleFacing3D,
    /// Whether they cover what is behind by their alpha, the default, or
    /// add their light to it.
    #[serde(skip_serializing_if = "is_alpha")]
    pub blend: ParticleBlend3D,
    /// Lit by the scene, for smoke and dust that should darken at night;
    /// off, the default, for what gives its own light, drawn in its
    /// colours as they are.
    ///
    /// The light is the sun's — every directional light's, whatever its
    /// layers — and the ambient's, on a soft ball rather than a flat card:
    /// brighter on the side toward the sun. **No shadow falls on it, and no
    /// point or spot light reaches it**: smoke inside a dark room is lit as
    /// smoke outside, so there, pick its colour by hand. Particles cast no
    /// shadow either way.
    #[serde(skip_serializing_if = "is_no")]
    pub lit: bool,
    /// Metres of the world before an opaque surface over which a particle
    /// fades, so that smoke meets a floor or a wall without the straight edge
    /// where its flat quad goes into it. `0`, the default, fades nothing; the
    /// length of a particle is a good start.
    ///
    /// **Without effect where the project's ambient occlusion is off**
    /// (`default.render.ron`'s `ambient_occlusion`), as it is at the lower
    /// qualities phones and browsers start at unless asked for: what is behind
    /// is told by the depth drawn for it. Cut-out surfaces count as opaque;
    /// sprites, water and glass do not. Particles lying flat on the ground are
    /// all of them that near it: leave those at 0.
    #[serde(skip_serializing_if = "is_zero")]
    pub soft: f32,
    /// Particles keep the world position they were born at — smoke left
    /// behind a moving torch — rather than travelling with the emitter. On
    /// by default.
    ///
    /// Those of the [`rate`](Self::rate) are born along the way the emitter
    /// went since the last frame, so a fast one leaves an even trail. One
    /// that went faster than 500 m/s was moved by a teleport and starts
    /// where it is; after a shorter one, say so with
    /// [`reset_interpolation`](crate::physics_interpolation::reset_interpolation),
    /// which keeps what it has in the air.
    pub world_space: bool,
    /// Despawn the entity once it is not emitting, owes no burst and has no
    /// particle left: a one-off explosion that cleans up after itself.
    #[serde(skip_serializing_if = "is_no")]
    pub one_shot: bool,
    /// What is alive now. Never saved: a scene file says what an emitter
    /// is, not which sparks were in the air.
    ///
    /// Public only so `ParticleEmitter3D { rate: 5.0, ..Default::default() }`
    /// works outside this crate; its contents are not, and are read through
    /// [`particles`](Self::particles) and [`alive`](Self::alive).
    #[serde(skip)]
    pub state: Particles3D,
}

impl Default for ParticleEmitter3D {
    /// A small upward fountain of soft white dots that shrink and fade.
    fn default() -> Self {
        Self {
            emitting: true,
            rate: 20.0,
            max_particles: 256,
            lifetime: (0.8, 1.2),
            speed: (1.0, 2.0),
            direction: Vec3::Y,
            spread: 0.5,
            acceleration: Vec3::new(0.0, -2.0, 0.0),
            drag: 0.0,
            shape: EmitShape3D::Point,
            size: (0.2, 0.0),
            size_curve: None,
            speed_curve: None,
            color_start: [1.0, 1.0, 1.0, 1.0],
            color_end: [1.0, 1.0, 1.0, 0.0],
            gradient: None,
            alpha_curve: None,
            rotation: (0.0, 0.0),
            angular_velocity: (0.0, 0.0),
            texture: None,
            flipbook: None,
            facing: ParticleFacing3D::Camera,
            blend: ParticleBlend3D::Alpha,
            lit: false,
            soft: 0.0,
            world_space: true,
            one_shot: false,
            state: Particles3D::default(),
        }
    }
}

impl ParticleEmitter3D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "ParticleEmitter3D";

    /// Emits `count` particles at once on the next advance, on top of the
    /// rate — an explosion, a footstep's dust.
    pub fn burst(&mut self, count: u32) {
        self.state.births.burst(count);
    }

    /// How many particles are alive.
    pub fn alive(&self) -> usize {
        self.state.particles.len()
    }

    /// Every particle alive, for a caller that draws or tests them.
    pub fn particles(&self) -> &[Particle3D] {
        &self.state.particles
    }

    /// Whether a one-shot emitter has nothing left to do.
    pub fn is_finished(&self) -> bool {
        self.one_shot
            && !self.emitting
            && !self.state.births.has_burst()
            && self.state.particles.is_empty()
    }

    /// Restarts it: every particle gone, the rate's debt and the bursts
    /// forgotten, the generator reseeded, and where it was forgotten too,
    /// so it starts where it is — what an editor's preview does after an
    /// edit.
    pub fn restart(&mut self) {
        self.state = Particles3D::default();
    }

    /// The image its particles show whole and what they read it as, for its
    /// smaller levels; `None` with a flipbook, which cuts frames from a
    /// sheet: a level of it would mix in the frames beside each.
    pub fn whole_image(&self) -> Option<(&AssetPath, TextureUse)> {
        let path = self.texture.as_ref().filter(|_| self.shows_whole())?;
        Some((path, ParticlePicture3D::READ_AS))
    }

    /// Whether each particle shows its picture whole, not a frame of it.
    pub(crate) fn shows_whole(&self) -> bool {
        self.flipbook.is_none()
    }

    /// The flipbook's frames as parts of the texture, as loaded in
    /// `atlases`: empty without a flipbook, a texture to cut or an atlas
    /// loaded yet.
    pub(crate) fn frames(&self, atlases: Option<&Atlases>) -> Vec<[f32; 4]> {
        match (&self.flipbook, &self.texture) {
            (Some(flipbook), Some(_)) => flipbook.uvs_by_path(atlases),
            _ => Vec::new(),
        }
    }
}

/// `v`, or none where a number in it is none.
fn finite_or_zero(v: Vec3) -> Vec3 {
    if v.is_finite() {
        v
    } else {
        Vec3::ZERO
    }
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

fn is_zero_range(range: &(f32, f32)) -> bool {
    *range == (0.0, 0.0)
}

fn is_alpha(blend: &ParticleBlend3D) -> bool {
    *blend == ParticleBlend3D::Alpha
}

fn is_no(value: &bool) -> bool {
    !*value
}

#[cfg(test)]
mod format_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod write_tests;
