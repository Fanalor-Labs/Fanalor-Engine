//! A surface material's whole shader: the engine's prelude — bindings,
//! vertex stage, `SurfaceInput`, `Surface`, `standard_surface`, the
//! lighting and the fog — the material's uniforms and textures, its own
//! `surface()`, and each pass's fragment stage around it.
//!
//! The 3D twin of [`material::compose`](crate::material::compose): a sprite
//! material writes `fn fragment`, a surface material `fn surface(in:
//! SurfaceInput) -> Surface`, and the engine keeps the vertex stage, the
//! lighting and every pass. The standard surface is the same composition
//! of a `surface()` that returns `standard_surface(in)`.

use std::collections::HashSet;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use super::custom::CustomSlot;
use super::layouts::{CUSTOM_BLOCK_BINDING, CUSTOM_TEXTURE_BINDING};
use super::vertex_offset;
use super::words::tokens;
use crate::material::Layout;
use crate::texture::MAX_TEXTURE_LAYERS;

/// The function a surface material's WGSL defines.
pub const SURFACE_ENTRY: &str = "surface";

/// How many textures of its own a custom surface may sample, beside the
/// standard five, each of them a picture or up to
/// [`MAX_TEXTURE_LAYERS`] in layers. WebGL2 guarantees a shader stage 16, as
/// WebGPU's default limits do: with the shadow array, the specular cube, the
/// BRDF table, the decals' atlas and the ambient occlusion this leaves two, for what a lit
/// surface reads that is not its material's
/// (docs/decisions/189-a-materials-texture-may-hold-layers.md).
pub const CUSTOM_TEXTURES: usize = 4;

/// Whether the engine lights what a material's `surface()` returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SurfaceLighting {
    /// Lit by the frame's light and ambient (the standard block's `unlit`
    /// still turns it off).
    #[default]
    Lit,
    /// Drawn as its base colour, the lighting compiled out: Godot's
    /// `unshaded`.
    Unlit,
}

/// The `surface()` of a material with no shader: its `standard` block.
const STANDARD: &str =
    "fn surface(in: SurfaceInput) -> Surface {\n    return standard_surface(in);\n}\n";

/// The fragment entry points, after the material's source. `surface_color`
/// is the lighting (or not) the composer chose.
const ENTRIES: &str = r#"
// The engine's: each pass's fragment stage around `surface()`.

// Opaque: alpha 1 whatever the surface's, so a 3D overlay is see-through
// only where nothing was drawn.
@fragment
fn fs_opaque(vertex: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    occlusion3d_see(vertex.clip);
    let in = surface_input(vertex, front);
    let s = surface(in);
    return vec4<f32>(surface_color(s, in), 1.0);
}

// Cut out under the cutoff, opaque elsewhere: one sample a pixel.
@fragment
fn fs_mask(vertex: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    occlusion3d_see(vertex.clip);
    let in = surface_input(vertex, front);
    let s = surface(in);
    let color = surface_color(s, in);
    if s.alpha < surface_cutoff() {
        discard;
    }
    return vec4<f32>(color, 1.0);
}

// Cut out by alpha to coverage under MSAA: alpha sharpened to a pixel-wide
// ramp about the cutoff (Ben Golus's), which the samples cover in steps.
// The colour is written whole: the samples covered already weigh it by the
// coverage when they resolve, so premultiplying it too would darken every
// edge to coverage². The alpha output is the coverage (alpha to coverage
// reads it); the pipeline keeps the larger of it and what is there (`Max`),
// so over an opaque clear a covered sample stays opaque.
@fragment
fn fs_mask_coverage(vertex: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    occlusion3d_see(vertex.clip);
    let in = surface_input(vertex, front);
    let s = surface(in);
    let ramp = max(fwidth(s.alpha), 1.0e-4);
    let coverage = clamp((s.alpha - surface_cutoff()) / ramp + 0.5, 0.0, 1.0);
    return vec4<f32>(surface_color(s, in), coverage);
}

// Blended: premultiplied, as the 3D target and the composite are.
@fragment
fn fs_blend(vertex: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let in = surface_input(vertex, front);
    let s = surface(in);
    let alpha = clamp(s.alpha, 0.0, 1.0);
    return vec4<f32>(surface_color(s, in) * alpha, alpha);
}

// No colour: `surface()` run for its alpha alone, discarded under the
// cutoff. A masked surface's fragment stage in a pass that writes depth
// only, so a cut-out casts (stage 140's shadows) and occludes as it is
// drawn; an opaque one needs no fragment stage there.
@fragment
fn fs_cutout(vertex: VertexOut, @builtin(front_facing) front: bool) {
    let in = surface_input(vertex, front);
    let s = surface(in);
    if s.alpha < surface_cutoff() {
        discard;
    }
}

// The editor's ID pass: an opaque surface's id and depth, whole.
@fragment
fn fs_id(vertex: IdVertexOut) -> @location(0) vec4<u32> {
    return id_texel(vertex);
}

// The ID pass of a masked or blended surface: only where it shows — a
// mask above its cutoff, a blend above `ID_ALPHA_FLOOR` — so a click
// through a leaf's cut-out or a glass's clear part picks what is behind.
@fragment
fn fs_id_cutout(vertex: IdVertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<u32> {
    let in = surface_input(id_vertex(vertex), front);
    let s = surface(in);
    if s.alpha < max(surface_cutoff(), ID_ALPHA_FLOOR) {
        discard;
    }
    return id_texel(vertex);
}
"#;

/// The fragment entry points every composed surface shader has, by pass:
/// the main pass's four, the depth-only cut-out and the ID pass's two.
pub const SURFACE_ENTRIES: [&str; 7] = [
    "fs_opaque",
    "fs_mask",
    "fs_mask_coverage",
    "fs_blend",
    "fs_cutout",
    "fs_id",
    "fs_id_cutout",
];

/// What a composed shader says between the material's own text and the
/// engine's.
const ENGINE_FROM: &str = "// The engine's: the material's uniforms and textures.";

/// Whether a composed `source` may draw a cut-out or a moved vertex
/// otherwise from one frame to the next: whether the material's own text
/// reads what the engine changes each frame, the time above all. By the
/// words it uses, comments aside, so a value of its own called `time` counts
/// too; a source not the composer's is taken to.
pub(super) fn reads_the_frame(source: &str) -> bool {
    let own = source
        .rsplit_once(ENGINE_FROM)
        .map_or(source, |(own, _)| own);
    tokens(own).any(|word| matches!(word, "time" | "frame" | "light_list"))
}

/// The whole WGSL for a surface material whose own source is `source`,
/// whose uniforms are laid out as `layout`, sampling `textures` (each a
/// WGSL name the source reads, at most [`CUSTOM_TEXTURES`]), lit as
/// `lighting` says.
///
/// A texture with layers is a `texture_2d_array`, read as
/// `textureSample(<name>, surface_sampler, uv, layer)`, and `<name>_layers`
/// is a constant of the shader's, how many it holds. `textureNumLayers`
/// would count the GPU's, which may be one more, and is refused.
///
/// The source sees everything in the prelude — `frame`, `standard`,
/// `surface_sampler`, `SurfaceInput`, `Surface`, `standard_surface(in)`,
/// `surface_uv(in)`, `light_surface(s, in)`, `apply_fog(color, world)`,
/// `sky_color(direction)` — plus `material` (its
/// uniforms) and its textures, and must define `fn surface(in:
/// SurfaceInput) -> Surface`. It may define
/// [`VERTEX_OFFSET_ENTRY`](super::VERTEX_OFFSET_ENTRY) too, `fn
/// vertex_offset(in: VertexInput) -> vec3<f32>`: an offset in the world,
/// in metres, added to each vertex after its model places it, in every
/// pass that draws it; its uniforms and textures are visible there
/// (`textureSampleLevel`, not `textureSample`, in a vertex stage). Its
/// text comes first, so naga reports an error in it at the material
/// file's own line numbers. `Err` when there
/// are too many textures or layers, or a name is no WGSL identifier; whether the result compiles is
/// [`SurfaceShader::new`](super::SurfaceShader::new)'s to say.
pub fn compose_surface(
    source: &str,
    layout: &Layout,
    textures: &[CustomSlot<'_>],
    lighting: SurfaceLighting,
) -> Result<String, String> {
    let declared = declare(textures)?;
    let color = match lighting {
        SurfaceLighting::Lit => "light_surface(decal3d_surface(s, in, standard.flags.y > 0.5), in)",
        SurfaceLighting::Unlit => "unlit_surface(decal3d_surface(s, in, true))",
    };
    // The material's own first: WGSL resolves module-scope names in any
    // order, and so an error in it is reported at its own line numbers.
    Ok(format!(
        "{source}\n\n{ENGINE_FROM}\n{block}@group(1) @binding({CUSTOM_BLOCK_BINDING})\nvar<uniform> material: Material;\n{declared}\n{prelude}{hook}\n// What `surface()` returns becomes: under its decals, lit, or as it is,\n// then fogged — the cap after the fog, so a fog colour past it cannot overflow either.\nfn surface_color(s: Surface, in: SurfaceInput) -> vec3<f32> {{\n    return min(apply_fog({color}, in.world), vec3<f32>(MAX_LIGHT));\n}}\n{ENTRIES}",
        prelude = crate::shader::SURFACE_3D,
        hook = vertex_offset::glue(source),
        block = layout.wgsl_struct_aligned(),
    ))
}

/// The declarations of `textures`, each at its binding, and of how many
/// layers those with layers hold.
fn declare(textures: &[CustomSlot<'_>]) -> Result<String, String> {
    if textures.len() > CUSTOM_TEXTURES {
        return Err(format!(
            "{} textures; a surface material samples at most {CUSTOM_TEXTURES} of its own, each \
             of which may hold layers: pictures read as one thing go in one, and a browser or a \
             phone reads no more than 16 in all with the engine's",
            textures.len()
        ));
    }
    let mut declared = String::new();
    let mut names = HashSet::new();
    for (i, CustomSlot { name, layers }) in textures.iter().enumerate() {
        if !crate::material::is_identifier(name) {
            return Err(format!("texture {name:?} is not a name WGSL takes"));
        }
        let counted = layers.map(|_| format!("{name}_layers"));
        for name in std::iter::once(*name).chain(counted.as_deref()) {
            if engine_names().contains(name) {
                return Err(format!(
                    "texture {name:?} is a name the engine's own shader declares: call yours \
                     something else, in the file and in its shader"
                ));
            }
            if !names.insert(name.to_owned()) {
                return Err(format!(
                    "{name:?} is two things: a texture with layers declares `<name>_layers`, \
                     how many; call one of them something else"
                ));
            }
        }
        let binding = CUSTOM_TEXTURE_BINDING + i as u32;
        declared.push_str(&format!("@group(1) @binding({binding}) var {name}: "));
        match layers {
            None => declared.push_str("texture_2d<f32>;\n"),
            Some(layers @ 0..=MAX_TEXTURE_LAYERS) => declared.push_str(&format!(
                "texture_2d_array<f32>;\nconst {name}_layers: u32 = {layers}u;\n"
            )),
            Some(layers) => {
                return Err(format!(
                    "texture {name:?} has {layers} layers: one holds at most {MAX_TEXTURE_LAYERS}"
                ))
            }
        }
    }
    Ok(declared)
}

/// Every module-scope name the composer declares around a material's
/// source — the prelude's functions, types, constants and bindings, the
/// `vertex_offset()` glue, the uniform block and the entry points — but
/// `surface` and `vertex_offset`, which the source defines. A texture
/// named one of them would be redefined in a line the author never
/// wrote; a clash with the source's own names is naga's to find, and
/// [`parse_error`]'s to say.
fn engine_names() -> &'static HashSet<String> {
    static NAMES: LazyLock<HashSet<String>> = LazyLock::new(|| {
        // With the glue it calls, as every composed shader has it.
        let prelude = format!("{}{}", crate::shader::SURFACE_3D, vertex_offset::still());
        let module = wgpu::naga::front::wgsl::parse_str(&prelude)
            .unwrap_or_else(|e| panic!("the engine's prelude parses: {e}"));
        let mut names: HashSet<String> = module
            .functions
            .iter()
            .filter_map(|(_, f)| f.name.clone())
            .chain(
                module
                    .global_variables
                    .iter()
                    .filter_map(|(_, g)| g.name.clone()),
            )
            .chain(module.constants.iter().filter_map(|(_, c)| c.name.clone()))
            .chain(module.types.iter().filter_map(|(_, t)| t.name.clone()))
            .chain(module.entry_points.iter().map(|e| e.name.clone()))
            .collect();
        names.extend(SURFACE_ENTRIES.iter().map(|e| (*e).to_owned()));
        names.extend(["material", "Material", "surface_color"].map(str::to_owned));
        names
    });
    &NAMES
}

/// What `error`, naga's on reading a composed `source`, is to the material's
/// author. A name of theirs that the engine declares too is a redefinition
/// to naga, which shows the engine's line, far under the last of their
/// file: here it is their own line and what to do about it.
pub(super) fn parse_error(error: &wgpu::naga::front::wgsl::ParseError, source: &str) -> String {
    let said = error.emit_to_string(source);
    let name = error
        .message()
        .strip_prefix("redefinition of `")
        .and_then(|rest| rest.strip_suffix('`'))
        .filter(|name| engine_names().contains(*name));
    let own = source.rfind(ENGINE_FROM).unwrap_or(source.len());
    let at = error
        .labels()
        .map(|(span, _)| span.location(source))
        .find(|at| (at.offset as usize) < own);
    match (name, at) {
        (Some(name), Some(at)) => format!(
            "wgsl:{}:{}: `{name}` is a name the engine's own shader declares: call yours \
             something else, here and where it is used. A release may declare more, each with \
             `3d` or `3D` in it",
            at.line_number, at.line_position
        ),
        _ => said,
    }
}

/// The standard surface's whole shader: [`compose_surface`] of a
/// `surface()` that returns `standard_surface(in)`, no uniforms, no
/// textures, lit.
pub fn standard_source() -> String {
    let empty = Layout::new(&Default::default()).expect("no uniforms fit");
    compose_surface(STANDARD, &empty, &[], SurfaceLighting::Lit)
        .expect("no textures is within the budget")
}
