//! What a 3D joint carries from one step to the next.

use fanalor_render::glam::Vec3;

/// The impulses a 3D joint accumulated, carried from one step to the next.
///
/// Each is one sub-step's: the solver warm starts every sub-step with them,
/// so a constraint's force is its impulse over the sub-step. The vectors
/// are in world space, as a contact's friction is remembered, so a body
/// that turned between steps projects them rather than losing them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct JointImpulses3D {
    /// Holding the anchors together (fixed, hinge, ball), pulling one to the
    /// other (mouse), or keeping a slider's anchor on its line (prismatic,
    /// across the axis only).
    pub linear: Vec3,
    /// Holding the turn (fixed, prismatic), or a hinge's axes together.
    pub angular: Vec3,
    /// A rod held at its length (distance, `min == max`).
    pub axial: f32,
    /// The spring's, pulling towards its rest (hinge, prismatic).
    pub spring: f32,
    /// The motor's (hinge, prismatic).
    pub motor: f32,
    /// The lower limit's: a hinge's angle, a slider's travel, a ball's
    /// twist, a distance's `min`.
    pub lower: f32,
    /// The upper limit's, as `lower`.
    pub upper: f32,
    /// A ball's cone.
    pub cone: f32,
}
