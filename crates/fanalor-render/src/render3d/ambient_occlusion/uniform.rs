//! The block `occlusion3d.wgsl` reads: group 0 binding 11.

use bytemuck::{Pod, Zeroable};

use super::AmbientOcclusion3D;
use crate::render3d::view::View3D;

/// How a depth becomes metres, how the view is laid out, and what is drawn.
/// Zero, as the buffer is made, is none: nothing is read.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(in crate::render3d) struct OcclusionGpu {
    depth: [f32; 4],
    view: [f32; 4],
    params: [f32; 4],
}

impl OcclusionGpu {
    /// Nothing drawn: a surface sees all of its ambient, a particle fades by
    /// nothing.
    pub const NONE: Self = Self {
        depth: [0.0; 4],
        view: [0.0; 4],
        params: [0.0; 4],
    };

    /// That of `view` drawn `height` pixels high, darkened as `look` says.
    pub fn new(view: &View3D, height: u32, look: AmbientOcclusion3D) -> Self {
        let look = look.sanitized();
        let p = view.projection;
        let flat = view.is_orthographic();
        // A perspective's d is (P22·z + P32) / −z, an orthographic's
        // P22·z + P32, for z in front of the eye, where it is negative.
        let depth = if flat {
            [-1.0, p.w_axis.z, 0.0, p.z_axis.z]
        } else {
            [0.0, p.w_axis.z, 1.0, p.z_axis.z]
        };
        Self {
            depth,
            view: [
                1.0 / p.x_axis.x,
                1.0 / p.y_axis.y,
                p.y_axis.y * 0.5 * height.max(1) as f32,
                if flat { 1.0 } else { 0.0 },
            ],
            params: [
                look.radius,
                look.intensity,
                if look.darkens() { 1.0 } else { 0.0 },
                1.0,
            ],
        }
    }

    #[cfg(test)]
    fn metres(&self, depth: f32) -> f32 {
        let d = self.depth;
        ((d[0] * depth + d[1]) / (d[2] * depth + d[3]).max(1.0e-12)).min(1.0e6)
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Vec4};

    use super::*;

    #[test]
    fn a_depth_is_metres_again_through_every_projection() {
        let views = [
            View3D::perspective(Affine3A::IDENTITY, 1.0, 1.5, 0.1, None),
            View3D::perspective(Affine3A::IDENTITY, 1.0, 1.5, 0.1, Some(100.0)),
            View3D::orthographic(Affine3A::IDENTITY, 5.0, 1.5, 0.0, 100.0),
        ];
        for view in views {
            let gpu = OcclusionGpu::new(&view, 200, AmbientOcclusion3D::default());
            for metres in [0.2, 1.0, 9.0, 80.0] {
                let clip = view.view_projection() * Vec4::new(0.0, 0.0, -metres, 1.0);
                let got = gpu.metres(clip.z / clip.w);
                assert!((got - metres).abs() < metres * 1.0e-4, "{got} {metres}");
            }
            assert!(gpu.metres(0.0) >= 99.0, "nothing drawn is far away");
            // Pixels a metre covers there: up from the middle, by hand.
            let clip = view.view_projection() * Vec4::new(0.0, 1.0, -1.0, 1.0);
            assert!((gpu.view[2] - clip.y / clip.w * 100.0).abs() < 1.0e-3);
        }
    }
}
