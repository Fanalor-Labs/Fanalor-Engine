//! What picks a surface pipeline: the shader, the vertex layout, the
//! alpha class, the sides, the winding and the pass.

use super::standard::AlphaMode;
use crate::render3d::winding::Winding;

/// What a surface's alpha does to its pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum AlphaClass {
    /// Written, depth-tested and written.
    #[default]
    Opaque,
    /// Cut out: discarded under the cutoff, or alpha to coverage under
    /// MSAA.
    Mask,
    /// Blended premultiplied, depth-tested, not written.
    Blend,
}

impl AlphaClass {
    /// The class of `mode`.
    pub fn of(mode: AlphaMode) -> Self {
        match mode {
            AlphaMode::Opaque => Self::Opaque,
            AlphaMode::Mask(_) => Self::Mask,
            AlphaMode::Blend => Self::Blend,
        }
    }
}

/// Which pass a surface pipeline draws for: the main colour pass, the
/// shadow map's, the editor's ID pass and the camera's depth alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SurfacePass {
    /// The camera's colour and depth.
    #[default]
    Main,
    /// A shadow cascade's depth, from the light: no colour, casters in
    /// front of the cascade flattened onto it (`vs_shadow`), an opaque
    /// surface with no fragment stage, a masked one cut out (`fs_cutout`).
    Shadow,
    /// The editor's ID pass (stage 146): each fragment's instance id and
    /// depth into the bank's target — the pick's
    /// [`PICK_FORMAT`](crate::render3d::PICK_FORMAT), or the outline's
    /// [`MASK_FORMAT`](crate::render3d::MASK_FORMAT), the id alone — depth
    /// tested and written whatever the alpha class — an opaque surface
    /// whole (`fs_id`), a masked or blended one where it shows
    /// (`fs_id_cutout`) — so a click picks what is seen.
    Id,
    /// The camera's depth alone, one sample a pixel, drawn before the main
    /// pass for its ambient occlusion: the main pass's own vertex entries and
    /// group 0, an opaque surface with no fragment stage, a masked one cut
    /// out.
    Depth,
}

/// What a surface pipeline's vertex stage reads: a mesh's own vertices
/// and the instance's placement, and for a skinned mesh its joints too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SurfaceVertex {
    /// [`Vertex3D`](crate::render3d::Vertex3D) and
    /// [`Instance3D`](crate::render3d::Instance3D).
    #[default]
    Plain,
    /// Those and the mesh's [`SkinVertex3D`](crate::render3d::SkinVertex3D)
    /// stream, posed by a [`JointPalette3D`](crate::render3d::JointPalette3D)
    /// bound in group 2 (stage 155): the `_skinned` vertex entries.
    Skinned,
}

impl SurfaceVertex {
    /// `pass`'s vertex entry point for this layout, the main pass's for the
    /// depth drawn before it, which is of the same vertices. Every pair is named, so
    /// a pass added is a compile error here, not a missing entry point
    /// when its pipeline is made.
    pub(crate) fn entry(self, pass: SurfacePass) -> &'static str {
        match (self, pass) {
            (Self::Plain, SurfacePass::Main | SurfacePass::Depth) => "vs_main",
            (Self::Plain, SurfacePass::Shadow) => "vs_shadow",
            (Self::Plain, SurfacePass::Id) => "vs_id",
            (Self::Skinned, SurfacePass::Main | SurfacePass::Depth) => "vs_main_skinned",
            (Self::Skinned, SurfacePass::Shadow) => "vs_shadow_skinned",
            (Self::Skinned, SurfacePass::Id) => "vs_id_skinned",
        }
    }
}

/// What picks a surface pipeline, within a bank made for one target
/// format and sample count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SurfaceKey {
    /// The shader's revision ([`SurfaceShader::revision`]): the standard
    /// one, or a custom material's.
    pub shader: u64,
    /// What the vertex stage reads.
    pub vertex: SurfaceVertex,
    /// Opaque, masked or blended.
    pub alpha: AlphaClass,
    /// Both faces drawn.
    pub double_sided: bool,
    /// Which way the instances' fronts wind ([`Winding::of`]).
    pub winding: Winding,
    /// The pass drawn for.
    pub pass: SurfacePass,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layout_and_pass_names_a_vertex_entry_the_prelude_has() {
        let mut names = Vec::new();
        for vertex in [SurfaceVertex::Plain, SurfaceVertex::Skinned] {
            for pass in [SurfacePass::Main, SurfacePass::Shadow, SurfacePass::Id] {
                let name = vertex.entry(pass);
                assert!(
                    crate::shader::SURFACE_3D.contains(&format!("fn {name}(")),
                    "{name} is not in the prelude"
                );
                assert!(!names.contains(&name), "{name} named twice");
                names.push(name);
            }
            assert_eq!(
                vertex.entry(SurfacePass::Depth),
                vertex.entry(SurfacePass::Main)
            );
        }
        assert_eq!(
            SurfaceVertex::Skinned.entry(SurfacePass::Id),
            "vs_id_skinned"
        );
    }
}
