//! A skinned mesh's second vertex stream: which joints hold each vertex,
//! and how much.

use bytemuck::{Pod, Zeroable};

/// One vertex's joints and weights, beside its
/// [`Vertex3D`](crate::render3d::Vertex3D): 16 bytes, two attributes — the
/// last two of WebGL2's sixteen the 3D pass budgets for
/// ([`Instance3D`](crate::render3d::Instance3D)).
///
/// `joints` index the skin's palette (`Uint16x4`, read as `vec4<u32>`);
/// `weights` are `Unorm16x4` (read as `vec4<f32>` in `0..=1`) and sum to
/// exactly `u16::MAX` — or to zero for a vertex no joint holds, which
/// stays with the mesh. [`new`](Self::new) makes them so.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Pod, Zeroable)]
pub struct SkinVertex3D {
    /// The four joints, indices into the skin's palette.
    pub joints: [u16; 4],
    /// Their weights, `u16::MAX` for one.
    pub weights: [u16; 4],
}

impl SkinVertex3D {
    /// The shader locations, 12 and 13: after the instance's 4 to 11.
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![
        12 => Uint16x4,
        13 => Unorm16x4,
    ];

    /// A vertex no joint holds: drawn where the mesh is.
    pub const RIGID: Self = Self {
        joints: [0; 4],
        weights: [0; 4],
    };

    /// The stream's layout, stepped per vertex. Its slot is
    /// [`slot`](Self::slot)'s.
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBUTES,
        }
    }

    /// The buffer slot the stream is bound at: after the mesh's vertices
    /// and the instances (2), or after the ID pass's ids too (3).
    pub fn slot(ids: bool) -> u32 {
        if ids {
            3
        } else {
            2
        }
    }

    /// `joints` weighted by `weights`, normalised: a weight that is not a
    /// finite positive number counts as none; the rest are scaled to sum
    /// to one and quantised so they sum to exactly `u16::MAX`, what
    /// rounding leaves over given to the largest. With no weight left the
    /// vertex is [`RIGID`](Self::RIGID)'s weights — held by no joint.
    pub fn new(joints: [u16; 4], weights: [f32; 4]) -> Self {
        let weights = weights.map(|w| if w.is_finite() && w > 0.0 { w } else { 0.0 });
        // Over the largest first, so four huge weights cannot sum past
        // what an `f32` holds.
        let largest = weights.iter().copied().fold(0.0, f32::max);
        if largest <= 0.0 {
            return Self {
                joints,
                weights: [0; 4],
            };
        }
        let weights = weights.map(|w| w / largest);
        let sum: f32 = weights.iter().sum();
        if !(sum.is_finite() && sum > 0.0) {
            return Self {
                joints,
                weights: [0; 4],
            };
        }
        let scale = f32::from(u16::MAX) / sum;
        let mut quantised = weights.map(|w| (w * scale).round().min(f32::from(u16::MAX)) as u16);
        let total: i32 = quantised.iter().map(|&q| i32::from(q)).sum();
        let largest = (0..4).max_by_key(|&i| quantised[i]).unwrap_or(0);
        let fixed = i32::from(quantised[largest]) + i32::from(u16::MAX) - total;
        quantised[largest] = fixed.clamp(0, i32::from(u16::MAX)) as u16;
        Self {
            joints,
            weights: quantised,
        }
    }

    /// The weights as the shader reads them, `0..=1`.
    pub fn unit_weights(&self) -> [f32; 4] {
        self.weights.map(|w| f32::from(w) / f32::from(u16::MAX))
    }

    /// As the GPU blends it: a joint past what a palette holds
    /// ([`MAX_JOINTS`](super::MAX_JOINTS)) gives no weight, so its share of
    /// the vertex stays with the mesh — the shader's identity term — rather
    /// than read another skin's matrix.
    pub fn sanitized(self) -> Self {
        let mut out = self;
        for i in 0..4 {
            if usize::from(out.joints[i]) >= super::MAX_JOINTS {
                out.weights[i] = 0;
            }
        }
        out
    }

    /// The largest joint index it gives weight to, if any.
    pub fn top_joint(&self) -> Option<u16> {
        (0..4)
            .filter(|&i| self.weights[i] > 0)
            .map(|i| self.joints[i])
            .max()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sum(v: &SkinVertex3D) -> u32 {
        v.weights.iter().map(|&w| u32::from(w)).sum()
    }

    #[test]
    fn weights_are_normalised_to_one_exactly() {
        let half = SkinVertex3D::new([0, 1, 0, 0], [2.0, 2.0, 0.0, 0.0]);
        assert_eq!(sum(&half), 65_535);
        assert!((half.unit_weights()[0] - 0.5).abs() < 1e-4);
        assert!((half.unit_weights()[1] - 0.5).abs() < 1e-4);
        // Thirds round to 21845 each: exact. Sevenths do not, and the
        // largest takes what is over.
        for weights in [
            [1.0, 1.0, 1.0, 0.0],
            [1.0, 2.0, 4.0, 0.0],
            [0.1, 0.2, 0.3, 0.4],
            [1e-9, 1.0, 1e-9, 1e-9],
            [3.0e38, 3.0e38, 0.0, 0.0],
        ] {
            let v = SkinVertex3D::new([0, 1, 2, 3], weights);
            assert_eq!(sum(&v), 65_535, "{weights:?} → {:?}", v.weights);
            let unit: f32 = v.unit_weights().iter().sum();
            assert!((unit - 1.0).abs() < 1e-4, "{weights:?}");
        }
    }

    #[test]
    fn bad_weights_count_as_none_and_none_is_rigid() {
        let v = SkinVertex3D::new([4, 5, 6, 7], [f32::NAN, 1.0, -1.0, f32::INFINITY]);
        assert_eq!(v.weights, [0, 65_535, 0, 0]);
        assert_eq!(v.top_joint(), Some(5));
        let rigid = SkinVertex3D::new([4, 5, 6, 7], [0.0; 4]);
        assert_eq!(rigid.weights, [0; 4]);
        assert_eq!(rigid.top_joint(), None);
    }

    #[test]
    fn a_joint_past_the_palette_gives_no_weight() {
        let v = SkinVertex3D::new([300, 2, 0, 0], [1.0, 1.0, 0.0, 0.0]).sanitized();
        assert_eq!(v.weights[0], 0);
        assert!(v.weights[1] > 30_000);
        assert_eq!(v.top_joint(), Some(2));
    }

    #[test]
    fn the_stream_is_two_attributes_in_sixteen_bytes() {
        assert_eq!(size_of::<SkinVertex3D>(), 16);
        let layout = SkinVertex3D::layout();
        assert_eq!(layout.array_stride, 16);
        assert_eq!(layout.attributes.len(), 2);
        assert_eq!(layout.attributes[0].format, wgpu::VertexFormat::Uint16x4);
        assert_eq!(layout.attributes[1].format, wgpu::VertexFormat::Unorm16x4);
        assert_eq!(layout.attributes[1].offset, 8);
    }
}
