//! A surface material's optional `vertex_offset()` (#259): whether its
//! source defines one, and the glue the composer writes between it and the
//! engine's vertex stage.
//!
//! The prelude's `vertex_out` — what every pass's vertex entry runs, main,
//! shadow and ID, plain and skinned — places a vertex in the world and adds
//! `engine_vertex_offset(...)` to it before the view sees it. The composer
//! defines `engine_vertex_offset`: zero for a material with no hook, its
//! `vertex_offset(in: VertexInput) -> vec3<f32>` for one with it. So a
//! vertex moves the same in the colour, the shadow and the pick, and a
//! material without the hook is the engine's vertex stage plus an exact 0.

use wgpu::naga;
use wgpu::naga::common::wgsl::TypeContext;

/// The function a surface material's WGSL may define beside `surface()`
/// to move its mesh's vertices: `fn vertex_offset(in: VertexInput) ->
/// vec3<f32>`, an offset in the world, in metres.
pub const VERTEX_OFFSET_ENTRY: &str = "vertex_offset";

/// The glue for a material with no `vertex_offset()`: no offset.
const STILL: &str = "
// The engine's: the material has no `vertex_offset()`.
fn engine_vertex_offset(vertex: VertexIn, instance: InstanceIn, world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.0);
}
";

/// The glue for a material with one: what it is handed, then its answer.
/// `VertexInput` is declared here, not in the prelude, so a material
/// without the hook keeps the name for its own.
const MOVED: &str = "
// What a material's `vertex_offset()` is handed, for one vertex (#259).
struct VertexInput {
    // Where the vertex is in the world: posed when skinned, placed by its
    // instance — before any offset.
    world: vec3<f32>,
    // Where it is in the mesh: posed when skinned, not yet placed.
    local: vec3<f32>,
    // Its normal in the world, unit length (zero where it has none).
    normal: vec3<f32>,
    // The mesh's texture coordinate.
    uv: vec2<f32>,
    // Where its instance's origin is in the world: its entity's place.
    origin: vec3<f32>,
    // The mesh instance's colour.
    tint: vec4<f32>,
    // Seconds since the game started, wrapped at an hour: `SurfaceInput`'s.
    time: f32,
};

// The engine's: what the material's `vertex_offset()` is handed.
fn engine_vertex_offset(vertex: VertexIn, instance: InstanceIn, world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    var in: VertexInput;
    in.world = world;
    in.local = vertex.position;
    in.normal = unit_or(normal, vec3<f32>(0.0));
    in.uv = vertex.uv;
    in.origin = vec3<f32>(instance.model_x.w, instance.model_y.w, instance.model_z.w);
    in.tint = instance.tint;
    in.time = frame.ambient.w;
    return vertex_offset(in);
}
";

/// The glue `source` needs: [`MOVED`] when it defines `vertex_offset`,
/// [`STILL`] otherwise.
pub(super) fn glue(source: &str) -> &'static str {
    if defines_vertex_offset(source) {
        MOVED
    } else {
        STILL
    }
}

/// What a surface pipeline's vertex stage may bind, as `(group, binding)`
/// — `None` for the whole group: the frame's block (group 0's binding 0,
/// the only one the shadow pass's group 0 has), every binding of the
/// material's group 1, and a skinned mesh's palette.
const VERTEX_VISIBLE: [(u32, Option<u32>); 3] = [(0, Some(0)), (1, None), (2, Some(0))];

/// `Ok` unless a vertex entry point of `module` — a composed shader whose
/// material's `vertex_offset()` is called — uses a global its vertex
/// stage cannot see: the lights, the shadow map, the sky's light (group
/// 0 past binding 0). Only the hook can reach those from a vertex stage,
/// so the global is said at the hook's line of `source`; left to wgpu,
/// it would be a device error when the pipeline is made, with no line.
pub(super) fn check_stages(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
    source: &str,
) -> Result<(), String> {
    let seen = |group: u32, binding: u32| {
        VERTEX_VISIBLE
            .iter()
            .any(|&(g, b)| g == group && b.is_none_or(|b| b == binding))
    };
    for (index, entry) in module.entry_points.iter().enumerate() {
        if entry.stage != naga::ShaderStage::Vertex {
            continue;
        }
        let uses = info.get_entry_point(index);
        for (handle, global) in module.global_variables.iter() {
            let Some(binding) = &global.binding else {
                continue;
            };
            if uses[handle].is_empty() || seen(binding.group, binding.binding) {
                continue;
            }
            let line = module
                .functions
                .iter()
                .find(|(_, f)| f.name.as_deref() == Some(VERTEX_OFFSET_ENTRY))
                .map_or(1, |(h, _)| {
                    module.functions.get_span(h).location(source).line_number
                });
            return Err(format!(
                "wgsl:{line}: `vertex_offset` reads `{}`, which a vertex stage cannot see \
                 (@group({}) @binding({})): it may read `frame`, `standard`, `material`, the \
                 standard and the material's textures and `surface_sampler`",
                global.name.as_deref().unwrap_or("?"),
                binding.group,
                binding.binding
            ));
        }
    }
    Ok(())
}

/// Whether a surface material's WGSL `source` defines the hook, `fn
/// vertex_offset`: whether the composer calls it — and whether what the
/// hook depends on (its `vertex_offset_max` margin) is read. Found by its
/// declaration, outside comments, without parsing.
pub fn defines_vertex_offset(source: &str) -> bool {
    defines_function(source, VERTEX_OFFSET_ENTRY)
}

/// Whether the composed shader `source` calls its material's
/// `vertex_offset()`: whether it holds the glue that does.
pub(super) fn is_called(source: &str) -> bool {
    source.contains(MOVED)
}

/// The glue a material with no `vertex_offset()` gets: what the prelude
/// parses with on its own.
pub(super) fn still() -> &'static str {
    STILL
}

/// `Ok` unless `module` — a composed shader that calls its material's
/// `vertex_offset()` — declares it in another shape than `fn
/// vertex_offset(in: VertexInput) -> vec3<f32>`: then what it takes and
/// returns, at the line of `source` it is on. naga would refuse it too, but
/// at the engine's call in the glue, a line the author never wrote.
pub(super) fn check_shape(module: &naga::Module, source: &str) -> Result<(), String> {
    let Some((handle, function)) = module
        .functions
        .iter()
        .find(|(_, f)| f.name.as_deref() == Some(VERTEX_OFFSET_ENTRY))
    else {
        return Ok(());
    };
    let types = module.to_ctx();
    let type_name = |ty: naga::Handle<naga::Type>| types.type_to_string(ty);
    let takes_input = matches!(
        function.arguments.as_slice(),
        [only] if module.types[only.ty].name.as_deref() == Some("VertexInput")
    );
    let returns_vec3 = function.result.as_ref().is_some_and(|r| {
        module.types[r.ty].inner
            == naga::TypeInner::Vector {
                size: naga::VectorSize::Tri,
                scalar: naga::Scalar::F32,
            }
    });
    if takes_input && returns_vec3 {
        return Ok(());
    }
    let arguments: Vec<String> = function.arguments.iter().map(|a| type_name(a.ty)).collect();
    let result = function
        .result
        .as_ref()
        .map_or_else(|| "nothing".to_owned(), |r| type_name(r.ty));
    let line = module
        .functions
        .get_span(handle)
        .location(source)
        .line_number;
    Err(format!(
        "wgsl:{line}: `vertex_offset` takes ({}) and returns {result}; the hook is `fn \
         vertex_offset(in: VertexInput) -> vec3<f32>`, an offset in the world in metres",
        arguments.join(", ")
    ))
}

/// Whether the WGSL `source` declares a function called `name`: the
/// keyword `fn` and then `name`, with only blank space and comments
/// between, outside every comment. WGSL has no strings, no macros and
/// declares functions only at module scope, so the two tokens in a row
/// are a declaration and nothing else; the comments are skipped as naga's
/// lexer skips them (`//` to the line's end, `/* */` nested). Cheap enough
/// for the editor's draft, which composes every frame: no parse.
///
/// A word is a run of letters, digits and `_` — WGSL's XID identifiers
/// but for a combining mark inside one, which would cut it short.
pub(super) fn defines_function(source: &str, name: &str) -> bool {
    let mut rest = source;
    // Whether the last token was `fn`, with nothing but blank space and
    // comments since.
    let mut after_fn = false;
    while let Some(c) = rest.chars().next() {
        if let Some(comment) = rest.strip_prefix("//") {
            rest = comment.find(is_line_end).map_or("", |end| &comment[end..]);
        } else if let Some(comment) = rest.strip_prefix("/*") {
            rest = block_comment_end(comment);
        } else if is_blank(c) {
            rest = &rest[c.len_utf8()..];
        } else if is_word(c) {
            let end = rest.find(|c: char| !is_word(c)).unwrap_or(rest.len());
            let word = &rest[..end];
            if after_fn && word == name {
                return true;
            }
            after_fn = word == "fn";
            rest = &rest[end..];
        } else {
            after_fn = false;
            rest = &rest[c.len_utf8()..];
        }
    }
    false
}

/// What follows the block comment whose `/*` came just before `rest`:
/// nested comments counted, the first character after the opening never
/// closing it (naga's lexer: `/*/` is still open); `""` when unterminated.
fn block_comment_end(rest: &str) -> &str {
    let mut chars = rest.chars();
    let mut depth = 1u32;
    let mut previous = chars.next();
    while let Some(c) = chars.next() {
        match (previous, c) {
            (Some('*'), '/') => {
                previous = None;
                depth -= 1;
                if depth == 0 {
                    return chars.as_str();
                }
            }
            (Some('/'), '*') => {
                previous = None;
                depth += 1;
            }
            _ => previous = Some(c),
        }
    }
    ""
}

/// Where a `//` comment ends: naga's `is_comment_end`.
fn is_line_end(c: char) -> bool {
    matches!(
        c,
        '\u{000a}'..='\u{000d}' | '\u{0085}' | '\u{2028}' | '\u{2029}'
    )
}

/// WGSL's blank space (Unicode `Pattern_White_Space`): naga's
/// `is_blankspace`.
fn is_blank(c: char) -> bool {
    matches!(
        c,
        '\u{0020}' | '\u{0009}'
            ..='\u{000d}' | '\u{0085}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}'
    )
}

/// A character of a word: an identifier's, a keyword's or a number's.
fn is_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_function_is_found_by_its_declaration_and_nothing_else() {
        let found = |source: &str| defines_function(source, VERTEX_OFFSET_ENTRY);
        assert!(found(
            "fn vertex_offset(in: VertexInput) -> vec3<f32> { return vec3(0.0); }"
        ));
        assert!(found("@must_use\nfn\n\tvertex_offset (in: VertexInput)"));
        assert!(found("fn /* the hook */ vertex_offset(in: VertexInput)"));
        assert!(found("fn // the hook\n vertex_offset(in: VertexInput)"));
        // In a comment, called, a longer name, a field, or no `fn`.
        assert!(!found(
            "// fn vertex_offset(in: VertexInput)\nfn surface() {}"
        ));
        assert!(!found(
            "/* fn vertex_offset() /* nested */ fn vertex_offset() */"
        ));
        assert!(!found("/*/ fn vertex_offset() */"), "`/*/` is still open");
        assert!(!found("fn surface() { let x = vertex_offset(in); }"));
        assert!(!found("fn vertex_offset_old(in: VertexInput)"));
        assert!(!found("fn my_vertex_offset(in: VertexInput)"));
        assert!(!found("struct S { vertex_offset: f32 }"));
        assert!(!found("fn surface() {} vertex_offset"));
        assert!(!found("fn: vertex_offset"), "something between");
        assert!(!found("/* unterminated fn vertex_offset("));
        assert!(!found(""));
    }

    #[test]
    fn the_glue_calls_the_hook_only_when_it_is_there() {
        let hook = "fn vertex_offset(in: VertexInput) -> vec3<f32> { return vec3(0.0); }";
        assert!(glue(hook).contains("return vertex_offset(in);"));
        assert_eq!(glue("fn surface(in: SurfaceInput) -> Surface {}"), still());
        // The name the prelude's `vertex_out` calls, in both.
        assert!(still().contains("fn engine_vertex_offset("));
        assert!(glue(hook).contains("fn engine_vertex_offset("));
        // `VertexInput` only for a material that opts in.
        assert!(glue(hook).contains("struct VertexInput {"));
        assert!(!still().contains("VertexInput"));
        assert!(!crate::shader::SURFACE_3D.contains("VertexInput"));
        assert!(crate::shader::SURFACE_3D.contains("engine_vertex_offset(vertex, instance,"));
        assert!(is_called(glue(hook)) && !is_called(still()));
    }

    /// `source` composed with no uniforms or textures, lit, and checked.
    fn checked(source: &str) -> Result<super::super::SurfaceShader, String> {
        let layout = crate::material::Layout::new(&Default::default()).expect("none fit");
        let composed = super::super::compose_surface(
            source,
            &layout,
            &[],
            super::super::SurfaceLighting::Lit,
        )?;
        super::super::SurfaceShader::new(composed, 0)
    }

    const SURFACE: &str =
        "fn surface(in: SurfaceInput) -> Surface {\n    return standard_surface(in);\n}\n";

    #[test]
    fn a_hook_composes_valid_and_moves_and_none_moves_nothing() {
        let hook = format!(
            "{SURFACE}fn vertex_offset(in: VertexInput) -> vec3<f32> {{\n    let t = in.time + in.world.x + in.local.y + in.normal.z + in.uv.x + in.origin.x + in.tint.a;\n    return vec3<f32>(sin(t) * 0.05, 0.0, 0.0);\n}}\n"
        );
        let shader = checked(&hook).unwrap_or_else(|e| panic!("{e}"));
        assert!(shader.moves_vertices());
        let still = checked(SURFACE).expect("valid");
        assert!(!still.moves_vertices());
        assert!(!super::super::SurfaceShader::standard().moves_vertices());
        assert_ne!(shader.revision(), still.revision());
    }

    #[test]
    fn a_broken_hook_says_what_and_where() {
        // Line 5 of the material's file.
        let error = checked(&format!(
            "{SURFACE}\nfn vertex_offset(in: VertexInput) -> vec3<f32> {{\n    return vec3<f32>(in.nope, 0.0, 0.0);\n}}\n"
        ))
        .expect_err("no such field");
        assert!(
            error.contains("nope") && error.contains("wgsl:6:"),
            "{error}"
        );
        // The wrong shape: what it returns, what it takes.
        for wrong in [
            "fn vertex_offset(in: VertexInput) -> vec4<f32> { return vec4<f32>(0.0); }",
            "fn vertex_offset(in: VertexInput, more: f32) -> vec3<f32> { return vec3<f32>(more); }",
            "fn vertex_offset() -> vec3<f32> { return vec3<f32>(0.0); }",
            "fn vertex_offset(in: SurfaceInput) -> vec3<f32> { return in.world; }",
        ] {
            let error = checked(&format!("{SURFACE}{wrong}\n")).expect_err(wrong);
            assert!(
                error.contains("fn vertex_offset(in: VertexInput) -> vec3<f32>")
                    && error.contains("wgsl:4:"),
                "said at the hook's own line 4: {wrong}: {error}"
            );
        }
        // A vertex stage has no derivatives: `textureSample` is refused,
        // `textureSampleLevel` is the way. The standard textures are the
        // vertex stage's too (the GPU pins it: headless_vertex_offset).
        let sampled = format!(
            "{SURFACE}fn vertex_offset(in: VertexInput) -> vec3<f32> {{\n    return textureSample(base_color_texture, surface_sampler, in.uv).rgb;\n}}\n"
        );
        assert!(checked(&sampled).is_err());
        assert!(checked(&sampled.replace(
            "textureSample(base_color_texture, surface_sampler, in.uv)",
            "textureSampleLevel(base_color_texture, surface_sampler, in.uv, 0.0)"
        ))
        .is_ok());
    }

    #[test]
    fn a_hook_reading_what_its_vertex_stage_cannot_see_is_said_at_its_line() {
        // The standard block and every material texture it may read.
        let standard = format!(
            "{SURFACE}fn vertex_offset(in: VertexInput) -> vec3<f32> {{\n    let mask = textureSampleLevel(occlusion_texture, surface_sampler, in.uv, 0.0).r;\n    return vec3<f32>(standard.factors.x * mask, 0.0, 0.0);\n}}\n"
        );
        assert!(checked(&standard).is_ok());
        // The lights, the shadow map and the sky's light are the fragment
        // stage's: the shadow pass's group 0 has none of them.
        for (read, name) in [
            ("vec3<f32>(f32(lights.counts.x))", "lights"),
            (
                "vec3<f32>(textureSampleLevel(brdf_table, sky_sampler, in.uv, 0.0).r)",
                "brdf_table",
            ),
            (
                "vec3<f32>(textureSampleLevel(sky_cube, sky_sampler, in.normal, 0.0).r)",
                "sky_cube",
            ),
        ] {
            let source = format!(
                "{SURFACE}\n\nfn vertex_offset(in: VertexInput) -> vec3<f32> {{\n    return {read};\n}}\n"
            );
            let error = checked(&source).expect_err(name);
            assert!(
                error.contains(&format!("`{name}`")) && error.starts_with("wgsl:6:"),
                "{name}: {error}"
            );
        }
        // The same read in `surface()` is the fragment stage's, and fine.
        assert!(checked(
            "fn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    s.roughness = f32(lights.counts.x);\n    return s;\n}\nfn vertex_offset(in: VertexInput) -> vec3<f32> {\n    return vec3<f32>(0.0);\n}\n"
        )
        .is_ok());
    }
}
