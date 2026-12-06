//! A 3D listener's frame: where it is and which way it faces.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};

use super::active_in;
use crate::hierarchy::{world_matrix_3d, Dimension};
use crate::transform3d::Transform3D;

/// Where the 3D listener is and which way it faces, in world space.
///
/// Its world translation and rotation; never its scale, so a listener
/// hung off a scaled model still hears metres as metres. Ears look down
/// the entity's −Z with right on +X, as a camera does — so a listener on
/// the camera hears what the picture shows on its left on the left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ears3D {
    /// The listener's world position, metres.
    pub position: Vec3,
    /// The listener's world rotation, unit length.
    pub rotation: Quat,
}

impl Ears3D {
    /// The frame of the listener on `entity`, composed through its
    /// parents: the ticked pose, not the drawn one (stage 150).
    ///
    /// A collapsed frame (a zero scale) has no rotation to take and faces
    /// down world −Z. A frame with a NaN or an infinity anywhere — its
    /// rotation as much as its position — is at NaN, which
    /// [`fanalor_audio::spatial3d`] hears as silence: ears that point
    /// nowhere hear nothing, rather than hearing as if unturned.
    pub fn of(world: &World, entity: Entity) -> Self {
        let matrix = world_matrix_3d(world, entity);
        if !matrix.is_finite() {
            return Self {
                position: Vec3::NAN,
                rotation: Quat::IDENTITY,
            };
        }
        let placed = Transform3D::from_matrix(matrix);
        Self {
            position: placed.translation,
            rotation: placed.rotation,
        }
    }

    /// Whether the frame is a place and a facing: no NaN, no infinity. A
    /// frame that is not hears its sources silent ([`Self::of`]).
    pub fn is_finite(&self) -> bool {
        self.position.is_finite() && self.rotation.is_finite()
    }

    /// `point`'s offset from the listener in its frame — right +X, up +Y,
    /// forward −Z — what [`fanalor_audio::spatial3d`] takes: turned by the
    /// inverse rotation, never scaled.
    pub fn local(&self, point: Vec3) -> Vec3 {
        self.rotation.inverse() * (point - self.position)
    }
}

/// Where 3D sources are heard from: the 3D listener
/// ([`active_in`]`(world, `[`Dimension::D3`]`)`) and its frame. `None`
/// with no active 3D listener: the engine plays every 3D source
/// unpositioned and says so once.
pub fn ears_3d(world: &World) -> Option<Ears3D> {
    active_in(world, Dimension::D3).map(|entity| Ears3D::of(world, entity))
}
