//! A surface material's optional `vertex_offset()` (#259): whether its
//! source defines one, and the glue the composer writes between it and the
//! engine's vertex stage.
//!
//! The prelude's `vertex_out` — what every pass's vertex entry runs, main,
//! shadow and ID, plain and skinned — places a vertex in the world and adds
//! `vertex_offset_of(...)` to it before the view sees it. The composer
//! defines `vertex_offset_of`: zero for a material with no hook, its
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
fn vertex_offset_of(vertex: VertexIn, instance: InstanceIn, world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.0);
}
";

/// The glue for a material with one: what it is handed, then its answer.
const MOVED: &str = "
// The engine's: what the material's `vertex_offset()` is handed.
fn vertex_offset_of(vertex: VertexIn, instance: InstanceIn, world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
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
    if defines_function(source, VERTEX_OFFSET_ENTRY) {
        MOVED
    } else {
        STILL
    }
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
        assert!(still().contains("fn vertex_offset_of("));
        assert!(glue(hook).contains("fn vertex_offset_of("));
        assert!(crate::shader::SURFACE_3D.contains("vertex_offset_of(vertex, instance,"));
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
        // `textureSampleLevel` is the way.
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
}
