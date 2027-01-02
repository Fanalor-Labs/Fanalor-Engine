//! One particle as the GPU reads it.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

/// A particle's quad, placed for the view it is drawn through: 64 bytes,
/// six attributes of WebGL2's sixteen, a quarter of its stride.
///
/// The axes say everything about how it faces — toward the camera, flat on
/// the ground, drawn out along its motion — so the shader has one case.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ParticleInstance3D {
    /// The quad's middle, in the world.
    pub position: [f32; 3],
    /// From the middle to the picture's right edge, in the world.
    pub right: [f32; 3],
    /// From the middle to the picture's top edge, in the world.
    pub up: [f32; 3],
    /// [`LIT`](Self::LIT) and [`ROUND`](Self::ROUND), or 0, and over them
    /// how softly it meets what is opaque ([`soft`](Self::soft)).
    pub flags: u32,
    /// What the picture is multiplied by: linear RGB, past 1 for what
    /// glows, and alpha.
    pub color: [f32; 4],
    /// The part of the picture shown, `(left, top, right, bottom)`, 65535
    /// for the picture's whole width or height ([`uv`](Self::uv)).
    pub uv: [u16; 4],
}

impl ParticleInstance3D {
    /// Lit by the sun and the ambient, rather than drawn in its own colour.
    pub const LIT: u32 = 1;

    /// A soft round dot in place of the texture: full in the middle,
    /// nothing at the edge.
    pub const ROUND: u32 = 2;

    /// What to add to [`flags`](Self::flags) for a particle that fades over
    /// its last `metres` before what is opaque behind it, rather than being
    /// cut where it goes into it; none for 0, and for less or no number.
    /// Without effect where nothing draws the depth it is told by
    /// ([`Renderer::set_ambient_occlusion`](crate::Renderer::set_ambient_occlusion)).
    /// Held in 1024ths of a metre: 64 metres at most.
    pub fn soft(metres: f32) -> u32 {
        // No number is 0, as what is below it is.
        u32::from((metres * 1024.0).round() as u16) << 16
    }

    /// The whole picture.
    pub const WHOLE: [u16; 4] = [0, 0, u16::MAX, u16::MAX];

    /// The shader locations, 0 to 5.
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x3,
        3 => Uint32,
        4 => Float32x4,
        5 => Unorm16x4,
    ];

    /// The one vertex buffer of a particle draw, stepped per instance; the
    /// six corners come from the vertex's index.
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBUTES,
        }
    }

    /// The part `(left, top, right, bottom)` of a picture, each `0..=1`, as
    /// [`uv`](Self::uv) holds it: to a 65535th, a sixteenth of a texel of a
    /// 4096 sheet.
    pub fn uv(rect: [f32; 4]) -> [u16; 4] {
        rect.map(|edge| (edge.clamp(0.0, 1.0) * f32::from(u16::MAX)).round() as u16)
    }

    /// Its middle, as a vector.
    pub fn middle(&self) -> Vec3 {
        Vec3::from(self.position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_soft_it_is_lies_over_its_flags() {
        let soft = ParticleInstance3D::soft;
        assert_eq!(soft(0.0), 0);
        assert_eq!((soft(-1.0), soft(f32::NAN)), (0, 0));
        assert_eq!(soft(0.5), 512 << 16);
        assert_eq!(
            soft(0.5) & (ParticleInstance3D::LIT | ParticleInstance3D::ROUND),
            0
        );
        assert_eq!(soft(f32::INFINITY), 0xffff << 16);
    }

    #[test]
    fn the_layout_follows_the_struct_within_webgl2_s_floor() {
        let layout = ParticleInstance3D::layout();
        assert_eq!(layout.array_stride, 64);
        assert!(layout.array_stride <= 255 && layout.attributes.len() <= 16);
        let mut end = 0;
        for attribute in layout.attributes {
            assert_eq!(attribute.offset, end, "no padding between");
            end += attribute.format.size();
        }
        assert_eq!(end, layout.array_stride);
    }

    #[test]
    fn a_frame_of_a_sheet_keeps_its_edges() {
        assert_eq!(
            ParticleInstance3D::uv([0.0, 0.0, 1.0, 1.0]),
            ParticleInstance3D::WHOLE
        );
        let quarter = ParticleInstance3D::uv([0.25, 0.5, 0.5, 2.0]);
        let back = quarter.map(|e| f32::from(e) / 65535.0);
        for (got, want) in back.into_iter().zip([0.25, 0.5, 0.5, 1.0]) {
            assert!((got - want).abs() < 1.0e-5, "{got} {want}");
        }
        assert_eq!(ParticleInstance3D::uv([f32::NAN; 4]), [0; 4]);
    }
}
