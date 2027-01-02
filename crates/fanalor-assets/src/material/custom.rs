//! A surface material's own shading: its WGSL `surface()` composed with its
//! uniforms and its named textures ([`custom_textures`](super::custom_textures)),
//! and checked.

use std::collections::BTreeMap;
use std::sync::Arc;

use fanalor_render::material::{Layout, Uniform, BLOCK_SIZE};
use fanalor_render::render3d::{
    compose_surface, defines_vertex_offset, CustomShading, SurfaceLighting, SurfaceShader,
    CUSTOM_TEXTURES,
};

use super::custom_textures::{in_layers, CustomTextureFile};

/// The uniform naming how far, in metres, a surface material's
/// `vertex_offset()` may move a vertex in the world: `"vertex_offset_max":
/// Float(0.3)`. Its meshes' world bounds grow by it on every side, so the
/// culling — the view's and each shadow cascade's — keeps a mesh moved
/// past its own box (Unreal's "Max World Position Offset Displacement").
/// The shader reads it as any uniform, `material.vertex_offset_max`, and
/// may bound its offset by it. A `Float` of 0 or more; left out, 0. A
/// shader without the hook reads none: there it is any uniform (#259).
pub const VERTEX_OFFSET_MAX: &str = "vertex_offset_max";

/// A surface material's own shading, composed and checked: what the frame
/// turns into a [`CustomShading`].
#[derive(Debug, Clone, PartialEq)]
pub struct CustomSurfaceSource {
    /// The composed, checked shader.
    pub shader: Arc<SurfaceShader>,
    /// Where each uniform sits in the block.
    pub layout: Layout,
    /// The uniforms' values, by name.
    pub uniforms: BTreeMap<String, Uniform>,
    /// Lit or not.
    pub lighting: SurfaceLighting,
}

impl CustomSurfaceSource {
    /// How far, in metres, its `vertex_offset()` may move a vertex: its
    /// [`VERTEX_OFFSET_MAX`] uniform, when its shader has the hook; 0
    /// when it has none, or names no margin. An infinite one is returned
    /// as is and grows no box ([`Aabb3::grown`]): no growth, not "never
    /// cull".
    ///
    /// [`Aabb3::grown`]: fanalor_render::render3d::Aabb3::grown
    pub fn vertex_offset_max(&self) -> f32 {
        match self.uniforms.get(VERTEX_OFFSET_MAX) {
            Some(Uniform::Float(margin)) if self.shader.moves_vertices() => margin.max(0.0),
            _ => 0.0,
        }
    }

    /// The uniform block for its values.
    pub fn block(&self) -> [u8; BLOCK_SIZE] {
        self.layout.block(&self.uniforms)
    }

    /// The shading the GPU material is made with.
    pub fn shading(&self) -> CustomShading {
        CustomShading {
            shader: Arc::clone(&self.shader),
            block: self.block(),
        }
    }
}

/// `fragment` — a surface material's WGSL — composed with `uniforms`, the
/// textures named in `textures` and `lighting`, and checked: the shading,
/// or what is wrong and where. Composing is cheap, checking is not;
/// [`compose_custom`] and [`check_custom`] split the two for a caller that
/// composes every frame and checks on change.
pub fn build_custom(
    fragment: &str,
    uniforms: &BTreeMap<String, Uniform>,
    textures: &BTreeMap<String, CustomTextureFile>,
    lighting: SurfaceLighting,
) -> Result<CustomSurfaceSource, String> {
    let (source, layout) = compose_custom(fragment, uniforms, textures, lighting)?;
    let shader = check_custom(source, textures.len())?;
    Ok(CustomSurfaceSource {
        shader,
        layout,
        uniforms: uniforms.clone(),
        lighting,
    })
}

/// The composed source and the uniforms' layout, not yet checked: `Err`
/// too for a [`VERTEX_OFFSET_MAX`] that is no `Float` of 0 or more when
/// `fragment` has a `vertex_offset()` — without one it is any uniform — and
/// for more textures than a surface has, with how to write them in fewer.
pub fn compose_custom(
    fragment: &str,
    uniforms: &BTreeMap<String, Uniform>,
    textures: &BTreeMap<String, CustomTextureFile>,
    lighting: SurfaceLighting,
) -> Result<(String, Layout), String> {
    let margin = uniforms
        .get(VERTEX_OFFSET_MAX)
        .filter(|_| defines_vertex_offset(fragment));
    match margin {
        None => {}
        Some(Uniform::Float(margin)) if *margin >= 0.0 => {}
        Some(other) => {
            return Err(format!(
                "uniform {VERTEX_OFFSET_MAX:?} is how far `vertex_offset()` moves a vertex, in \
                 metres: a Float of 0 or more, not {other:?}"
            ))
        }
    }
    let layout = Layout::new(uniforms)?;
    let slots: Vec<_> = textures
        .iter()
        .map(|(name, file)| file.slot(name))
        .collect();
    let source = compose_surface(fragment, &layout, &slots, lighting).map_err(|e| {
        if textures.len() > CUSTOM_TEXTURES {
            format!("{e}. {}", in_layers(textures))
        } else {
            e
        }
    })?;
    Ok((source, layout))
}

/// A [`compose_custom`]d source checked with naga.
pub fn check_custom(source: String, textures: usize) -> Result<Arc<SurfaceShader>, String> {
    SurfaceShader::new(source, textures).map(Arc::new)
}
