//! A composed surface shader, checked: what a surface pipeline is built
//! from.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, LazyLock, Once};

use wgpu::naga;

use super::compose::{parse_error, reads_the_frame, standard_source, CUSTOM_TEXTURES};
use super::layouts::{CUSTOM_BLOCK_BINDING, CUSTOM_TEXTURE_BINDING, SURFACE_TEXTURES};
use super::slots::OwnSlots;
use super::vertex_offset;

/// A [`compose_surface`](super::compose_surface)d shader that parsed and
/// validated, its bindings the engine's: safe to build a pipeline from.
///
/// Checked before compiled, as a sprite material is, because `wgpu`
/// reports a broken shader to an error scope rather than to its caller,
/// and a pipeline whose shader binds what its layout does not is a device
/// error; a broken material must fall back, not take the device down.
///
/// Its **revision** is its source's hash: the same text is one pipeline,
/// whichever material or preview composed it, and an edit is a new one.
#[derive(Debug)]
pub struct SurfaceShader {
    revision: u64,
    source: String,
    moves_vertices: bool,
    reads_frame: bool,
    slots: OwnSlots,
    /// Said once a shader: a material is made again at each change.
    unlike: Once,
}

static STANDARD: LazyLock<Arc<SurfaceShader>> = LazyLock::new(|| {
    Arc::new(
        SurfaceShader::new(standard_source(), 0)
            .unwrap_or_else(|e| panic!("the engine's standard surface validates: {e}")),
    )
});

impl SurfaceShader {
    /// `source`, composed with `textures` named textures, checked: it
    /// parses, validates, and binds nothing but what the composer declared
    /// — a material's own `@group` / `@binding` is refused, since the
    /// pipeline's layout is the engine's; it declares no `override` (the
    /// engine sets no pipeline constants, and one left unset fails the
    /// pipeline); it asks no texture how many layers it has, since the GPU's
    /// may have one more than the material's
    /// (`<name>_layers` is the count); and every entry point writes as WebGL2's GLSL ES 300,
    /// so what WebGL2 cannot run (`textureNumLevels`, `pack4x8unorm`) is
    /// refused on every platform rather than on a browser's. `Err` says
    /// what and where.
    ///
    /// What passes here can still be refused by a GPU's own compiler —
    /// Tint holds WGSL's fragment uniformity rule, which naga 30 lifts:
    /// [`SurfaceBank`](super::SurfaceBank) catches that in an error scope.
    pub fn new(source: String, textures: usize) -> Result<Self, String> {
        let module = naga::front::wgsl::parse_str(&source).map_err(|e| parse_error(&e, &source))?;
        if vertex_offset::is_called(&source) {
            vertex_offset::check_shape(&module, &source)?;
        }
        check_bindings(&module, textures)?;
        check_counts(&module, &source)?;
        if !module.overrides.is_empty() {
            return Err(
                "a surface material declares an `override`: the engine sets no pipeline \
                 constants — make it a uniform"
                    .to_owned(),
            );
        }
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .map_err(|e| e.emit_to_string(&source))?;
        if vertex_offset::is_called(&source) {
            vertex_offset::check_stages(&module, &info, &source)?;
        }
        crate::shader_check::webgl2(&module, &info)?;
        let mut hasher = DefaultHasher::new();
        source.hash(&mut hasher);
        Ok(Self {
            revision: hasher.finish(),
            moves_vertices: vertex_offset::is_called(&source),
            reads_frame: reads_the_frame(&source),
            slots: OwnSlots::of(&module),
            unlike: Once::new(),
            source,
        })
    }

    /// `source` as it is, unchecked: for a test of what the GPU does with
    /// what the checks would have refused.
    #[cfg(test)]
    pub(crate) fn unchecked(source: String) -> Self {
        let mut hasher = DefaultHasher::new();
        source.hash(&mut hasher);
        Self {
            revision: hasher.finish(),
            moves_vertices: vertex_offset::is_called(&source),
            reads_frame: reads_the_frame(&source),
            slots: OwnSlots::of(&naga::front::wgsl::parse_str(&source).expect("parses")),
            unlike: Once::new(),
            source,
        }
    }

    /// The standard surface's shader: a `surface()` returning the
    /// material's `standard` block. Composed and checked once a process.
    pub fn standard() -> Arc<Self> {
        Arc::clone(&STANDARD)
    }

    /// Its source's hash: what a pipeline built from it is keyed by.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The whole WGSL.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Whether its material's `vertex_offset()` moves its vertices
    /// ([`VERTEX_OFFSET_ENTRY`](super::VERTEX_OFFSET_ENTRY)): what a mesh
    /// drawn through it grows its bounds for.
    pub fn moves_vertices(&self) -> bool {
        self.moves_vertices
    }

    /// Whether its material's own text reads what changes from frame to
    /// frame, the time above all — `in.time`, `frame` — by the words it
    /// uses, so one that only might counts.
    pub fn reads_frame(&self) -> bool {
        self.reads_frame
    }

    /// The slots for textures of its own its group 1 has.
    pub(super) fn slots(&self) -> OwnSlots {
        self.slots
    }

    /// Says, once, that a material of it was handed a picture where it
    /// reads layers, or layers where it reads a picture: drawn white.
    pub(super) fn say_unlike(&self, slot: usize) {
        self.unlike.call_once(|| {
            let (read, given) = if self.slots.is_layered(slot) {
                ("layers", "one picture")
            } else {
                ("one picture", "layers")
            };
            log::warn!(
                "a surface shader reads {read} in its texture {slot} and was given {given}: \
                 it is white (`CustomSlot::layers` and `CustomImage` go together)"
            );
        });
    }
}

impl PartialEq for SurfaceShader {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
            || (self.revision == other.revision && self.source == other.source)
    }
}

/// Nothing of `module` asks a texture how many layers it has: an array of 1,
/// 6, 12, … has one more on the GPU
/// ([`texture_array`](crate::texture::array::texture_array)).
fn check_counts(module: &naga::Module, source: &str) -> Result<(), String> {
    let functions = module.functions.iter().map(|(_, function)| function);
    let entries = module.entry_points.iter().map(|entry| &entry.function);
    for function in functions.chain(entries) {
        let asks = function.expressions.iter().find(|(_, expression)| {
            matches!(
                expression,
                naga::Expression::ImageQuery {
                    query: naga::ImageQuery::NumLayers,
                    ..
                }
            )
        });
        if let Some((handle, _)) = asks {
            let at = function.expressions.get_span(handle).location(source);
            return Err(format!(
                "wgsl:{}: `textureNumLayers` may count one layer more than the material has: \
                 `<name>_layers` is how many its texture `<name>` holds",
                at.line_number
            ));
        }
    }
    Ok(())
}

/// Every resource `module` binds is one the composer declared, once: the
/// frame, its lights, the shadow map and its sampler, the sky's cube, the
/// BRDF table and their sampler, the decals and their atlas, the ambient
/// occlusion and its block (group 0), the standard block, its sampler and
/// five textures, the material's block and `textures` of its own (group 1),
/// and a skinned mesh's joint palette (group 2).
fn check_bindings(module: &naga::Module, textures: usize) -> Result<(), String> {
    let mut allowed: Vec<(u32, u32)> = (0..9).chain([10, 11]).map(|b| (0, b)).collect();
    allowed.extend((0..2 + SURFACE_TEXTURES).map(|b| (1, b)));
    allowed.push((1, CUSTOM_BLOCK_BINDING));
    allowed
        .extend((0..textures.min(CUSTOM_TEXTURES) as u32).map(|i| (1, CUSTOM_TEXTURE_BINDING + i)));
    let mut seen = Vec::new();
    for (_, global) in module.global_variables.iter() {
        let Some(binding) = &global.binding else {
            continue;
        };
        let at = (binding.group, binding.binding);
        let name = global.name.as_deref().unwrap_or("?");
        // The palette is the engine's own (skin3d.wgsl): a material's global
        // there is refused by its name, not reported as the palette.
        let palette = at == (2, 0) && name == "skin3d_palette";
        if !(allowed.contains(&at) || palette) || seen.contains(&at) {
            return Err(format!(
                "`{name}` is bound at @group({}) @binding({}): a surface material's bindings \
                 are the engine's — name a texture in the file's `textures`, a number in its \
                 `uniforms`",
                at.0, at.1
            ));
        }
        seen.push(at);
    }
    Ok(())
}
