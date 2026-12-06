//! A [`Transform3D`] as replication sends it (stage 156).
//!
//! A file stores a transform as RON and plain `postcard` would send its ten
//! floats raw — 40 bytes. On the wire it is:
//!
//! - its **translation** as three `f32`s, exact: a position is what a
//!   player aims at, and a bounded, bit-packed one needs a world size the
//!   engine does not know (**Not yet**);
//! - its **rotation** as the smallest three ([`SmallestThree`]): six bytes,
//!   canonical — `q` and `−q` encode alike, so an unchanged rotation is
//!   unchanged in the delta — and off by under 1.5 × 10⁻⁴ rad;
//! - its **scale** as one `f32` when its three axes are equal, as almost
//!   every replicated entity's is, else three ([`WireScale`]).
//!
//! 23 bytes for a uniformly scaled transform, 31 for one that is not.
//! Registered as `Transform3D`'s wire form in
//! [`ComponentRegistry::with_defaults`](crate::ComponentRegistry::with_defaults)
//! through [`replicate_interpolated_as`](crate::ComponentRegistry::replicate_interpolated_as).

use std::sync::atomic::{AtomicBool, Ordering};

use fanalor_render::glam::Vec3;

use super::Transform3D;

mod rotation;

pub use rotation::{NotSmallestThree, SmallestThree};

/// Whether a transform the wire could not carry as it was has been warned
/// about this run.
static WARNED: AtomicBool = AtomicBool::new(false);

/// A [`Transform3D`] in its wire form: see the module.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Transform3DWire {
    translation: [f32; 3],
    rotation: SmallestThree,
    scale: WireScale,
}

/// A scale on the wire: one number when every axis has it.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum WireScale {
    /// The same on every axis.
    Uniform(f32),
    /// Per axis.
    Axes([f32; 3]),
}

impl Transform3DWire {
    /// The rotation's six bytes, as they travel.
    pub fn rotation(&self) -> SmallestThree {
        self.rotation
    }

    /// The scale, as it travels.
    pub fn scale(&self) -> WireScale {
        self.scale
    }
}

impl From<&Transform3D> for Transform3DWire {
    fn from(transform: &Transform3D) -> Self {
        let rotation = transform.rotation;
        if !rotation.is_finite() || rotation.length_squared() == 0.0 {
            warn("a rotation that is not a rotation (zero or not finite), sent as none");
        }
        let s = transform.scale;
        Self {
            translation: transform.translation.to_array(),
            rotation: SmallestThree::encode(rotation),
            scale: if s.x == s.y && s.y == s.z {
                WireScale::Uniform(s.x)
            } else {
                WireScale::Axes(s.to_array())
            },
        }
    }
}

impl From<Transform3DWire> for Transform3D {
    /// The transform, repaired as a file's is: a translation or scale
    /// that is not finite is reset, warned once. The rotation is unit by
    /// construction.
    fn from(wire: Transform3DWire) -> Self {
        let translation = Vec3::from_array(wire.translation);
        let scale = match wire.scale {
            WireScale::Uniform(s) => Vec3::splat(s),
            WireScale::Axes(axes) => Vec3::from_array(axes),
        };
        let translation = if translation.is_finite() {
            translation
        } else {
            warn("a translation that is not finite, read as the origin");
            Vec3::ZERO
        };
        let scale = if scale.is_finite() {
            scale
        } else {
            warn("a scale that is not finite, read as one");
            Vec3::ONE
        };
        Self {
            translation,
            rotation: wire.rotation.decode(),
            scale,
        }
    }
}

/// Says `what` once per run.
fn warn(what: &str) {
    if !WARNED.swap(true, Ordering::Relaxed) {
        log::warn!("a replicated Transform3D had {what} (further ones are carried without a word)");
    }
}

#[cfg(test)]
mod tests;
