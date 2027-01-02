//! Which way a 3D particle's quad is turned, seen through a view.

use fanalor_render::glam::{Vec2, Vec3};
use fanalor_render::render3d::View3D;
use serde::{Deserialize, Serialize};

use crate::sprite3d::{quad, Billboard3D};

/// Which way each of an emitter's quads is turned.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum ParticleFacing3D {
    /// Toward the camera from every side: smoke, fire, magic.
    #[default]
    Camera,
    /// Upright, turned toward the camera about the world's Y: flames and
    /// blades of grass, which should not lean back as the camera rises.
    YAxis,
    /// Flat on the ground, facing up, its picture's top toward the world's
    /// −Z: a ring of dust, a ripple. Level whatever the emitter's tilt.
    Ground,
    /// Drawn out along its motion, turned about it toward the camera:
    /// sparks, rain. Its width is the particle's size; its length that and
    /// what it covers in `stretch` seconds, as seen from the camera: one
    /// that comes straight at it, or stands still, is as wide as it is long,
    /// facing it.
    Motion {
        /// Seconds of its motion added to its length.
        stretch: f32,
    },
}

impl ParticleFacing3D {
    /// Every kind, as an editor lists them.
    pub const ALL: [Self; 4] = [
        Self::Camera,
        Self::YAxis,
        Self::Ground,
        Self::Motion { stretch: 0.05 },
    ];

    /// Whether it faces the camera: what a scene file leaves unwritten.
    pub fn is_camera(&self) -> bool {
        *self == Self::Camera
    }

    /// What an editor calls it.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Camera => "camera",
            Self::YAxis => "camera, upright",
            Self::Ground => "ground",
            Self::Motion { .. } => "along motion",
        }
    }

    /// The seconds of motion a particle's length gains: 0 but along the
    /// motion, and for a stretch that is negative or not finite.
    pub(super) fn stretch(&self) -> f32 {
        match *self {
            Self::Motion { stretch } if stretch.is_finite() => stretch.max(0.0),
            _ => 0.0,
        }
    }
}

/// An emitter's facing worked out for one view: the axes its quads share,
/// and what one along its motion is turned by.
pub(super) struct Facing {
    right: Vec3,
    up: Vec3,
    /// The seconds of motion added to the length; `None` for a facing that
    /// is not the motion's.
    stretch: Option<f32>,
    eye: Vec3,
    /// The view's own back, for an orthographic one: every particle is seen
    /// along it.
    back: Option<Vec3>,
}

impl Facing {
    pub fn new(facing: ParticleFacing3D, view: &View3D) -> Self {
        let toward = |billboard| {
            let rotation = quad::facing(billboard, Default::default(), view);
            (rotation * Vec3::X, rotation * Vec3::Y)
        };
        let (right, up) = match facing {
            ParticleFacing3D::YAxis => toward(Billboard3D::YAxis),
            ParticleFacing3D::Ground => (Vec3::X, Vec3::NEG_Z),
            ParticleFacing3D::Camera | ParticleFacing3D::Motion { .. } => toward(Billboard3D::Full),
        };
        Self {
            right,
            up,
            stretch: matches!(facing, ParticleFacing3D::Motion { .. }).then(|| facing.stretch()),
            eye: view.eye,
            back: view.is_orthographic().then_some(-view.forward),
        }
    }

    /// Whether a quad's axes need its velocity.
    pub fn follows_motion(&self) -> bool {
        self.stretch.is_some()
    }

    /// The half axes of a quad `half` metres from middle to side at
    /// `position`, turned by `rotation` in its plane or, along the motion,
    /// drawn out by `velocity`.
    pub fn axes(&self, position: Vec3, velocity: Vec3, rotation: f32, half: f32) -> (Vec3, Vec3) {
        if let Some(stretch) = self.stretch {
            let to_eye = self.back.unwrap_or(self.eye - position);
            let side = velocity.cross(to_eye);
            let drawn_out = velocity * (stretch * 0.5);
            // Still, or within rounding of straight at the eye.
            let straight = 1e-10 * velocity.length_squared() * to_eye.length_squared();
            let Some(side) = Some(side.length_squared())
                .filter(|&turned| turned > straight)
                .map(|turned| side / turned.sqrt())
            else {
                return (self.right * half, self.up * half);
            };
            // The dot it is at rest faces the eye, its top the way it is
            // seen to go, and only what the motion adds lies along the
            // motion: end on that closes up, and the dot is left.
            let top = to_eye.cross(side).normalize_or_zero();
            return (side * half, top * half + drawn_out);
        }
        if rotation == 0.0 {
            return (self.right * half, self.up * half);
        }
        let turn = Vec2::from_angle(rotation) * half;
        (
            self.right * turn.x + self.up * turn.y,
            self.up * turn.x - self.right * turn.y,
        )
    }
}
