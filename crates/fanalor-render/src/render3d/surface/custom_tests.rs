//! Composing and checking a custom surface shader.

use std::collections::BTreeMap;
use std::sync::Arc;

use wgpu::naga;

use super::slots::OwnSlots;
use super::*;
use crate::material::{Layout, Uniform};

const TINTED: &str = "fn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    let mask = textureSample(mask, surface_sampler, in.uv).r;\n    s.base_color = s.base_color * material.tint.rgb * mask;\n    s.roughness = material.roughness;\n    return s;\n}\n";

fn layout() -> Layout {
    let uniforms: BTreeMap<String, Uniform> = [
        ("roughness".to_owned(), Uniform::Float(0.5)),
        ("tint".to_owned(), Uniform::Color((1.0, 0.5, 0.25, 1.0))),
    ]
    .into_iter()
    .collect();
    Layout::new(&uniforms).expect("fits")
}

fn checked(
    source: &str,
    textures: &[&str],
    lighting: SurfaceLighting,
) -> Result<SurfaceShader, String> {
    layered(source, &pictures(textures), lighting)
}

fn layered(
    source: &str,
    textures: &[CustomSlot<'_>],
    lighting: SurfaceLighting,
) -> Result<SurfaceShader, String> {
    let composed = compose_surface(source, &layout(), textures, lighting)?;
    SurfaceShader::new(composed, textures.len())
}

fn pictures<'a>(names: &[&'a str]) -> Vec<CustomSlot<'a>> {
    names.iter().copied().map(CustomSlot::picture).collect()
}

fn module(source: &str) -> naga::Module {
    naga::front::wgsl::parse_str(source).expect("parses")
}

#[test]
fn a_custom_surface_composes_valid_from_the_standard_one() {
    let shader = checked(TINTED, &["mask"], SurfaceLighting::Lit).expect("valid");
    assert!(shader.source().contains("var mask: texture_2d<f32>"));
    // Its own result, then the decals, then the light.
    let lit = "light_surface(decal3d_surface(s, in, standard.flags.y > 0.5), in)";
    assert!(shader.source().contains(lit));
    let module = module(shader.source());
    for entry in SURFACE_ENTRIES {
        assert!(
            module.entry_points.iter().any(|e| e.name == entry),
            "{entry}"
        );
    }
    // The depth-only cut-out writes no colour.
    let cutout = module
        .entry_points
        .iter()
        .find(|e| e.name == "fs_cutout")
        .expect("emitted");
    assert!(cutout.function.result.is_none());
    let unlit = checked(TINTED, &["mask"], SurfaceLighting::Unlit).expect("valid");
    let as_it_is = "return min(apply_fog(unlit_surface(decal3d_surface(s, in, true)), in.world), \
                    vec3<f32>(MAX_LIGHT));";
    assert!(unlit.source().contains(as_it_is));
    assert_ne!(unlit.revision(), shader.revision(), "another shader");
}

/// What the lamps' shadows are read with is in the same scope as the
/// material's own source, and keeps out of its names' way.
#[test]
fn a_game_s_own_lamp_and_cube_names_compose() {
    let source = format!(
        "struct LampTile {{ at: vec4<f32> }};\n\
         struct LampsGpu {{ tiles: array<LampTile, 2> }};\n\
         fn cube_face(d: vec3<f32>) -> u32 {{ return u32(d.x > 0.0); }}\n\
         fn lamp_shadow(x: f32) -> f32 {{ return x; }}\n\
         fn light_clip(c: vec4<f32>) -> vec4<f32> {{ return c; }}\n{TINTED}"
    );
    checked(&source, &["mask"], SurfaceLighting::Lit).expect("composes");
}

#[test]
fn the_same_source_is_the_same_revision() {
    let a = checked(TINTED, &["mask"], SurfaceLighting::Lit).expect("valid");
    let b = checked(TINTED, &["mask"], SurfaceLighting::Lit).expect("valid");
    assert_eq!(a.revision(), b.revision());
    assert_eq!(a, b);
    let edited = checked(
        &TINTED.replace("mask;", "mask * 0.5;"),
        &["mask"],
        SurfaceLighting::Lit,
    )
    .expect("valid");
    assert_ne!(edited.revision(), a.revision());
    let standard = SurfaceShader::standard();
    assert_eq!(standard.source(), standard_source());
    assert!(
        Arc::ptr_eq(&standard, &SurfaceShader::standard()),
        "once a process"
    );
}

#[test]
fn a_broken_surface_says_what_and_where() {
    let error = checked(
        "fn surface(in: SurfaceInput) -> Surface { var s = standard_surface(in); s.alpha = material.nope; return s; }",
        &[],
        SurfaceLighting::Lit,
    )
    .expect_err("no such field");
    assert!(error.contains("nope"), "{error}");
    let missing = checked("fn other() {}", &[], SurfaceLighting::Lit).expect_err("no surface()");
    assert!(missing.contains("surface"), "{missing}");
    let wrong = checked(
        "fn surface(in: SurfaceInput) -> vec4<f32> { return vec4<f32>(1.0); }",
        &[],
        SurfaceLighting::Lit,
    );
    assert!(wrong.is_err(), "returns the wrong type");
    // A texture it reads but did not name.
    assert!(checked(TINTED, &[], SurfaceLighting::Lit).is_err());
}

#[test]
fn a_fifth_texture_or_a_bad_name_is_refused() {
    let compose =
        |names: &[&str]| compose_surface(TINTED, &layout(), &pictures(names), SurfaceLighting::Lit);
    let error = compose(&["a", "b", "c", "d", "e"]).expect_err("five textures");
    for says in ["5 textures", "at most 4", "may hold layers", "16"] {
        assert!(error.contains(says), "{says}: {error}");
    }
    assert!(compose(&["not a name"]).is_err());
    assert!(compose(&["__x"]).is_err());
    let twice = compose(&["a", "a"]).expect_err("one name for two");
    assert!(twice.contains("\"a\" is two things"), "{twice}");
    // One composed by hand past the composer's check is refused too, not
    // left to the pipeline.
    let own = "@group(1) @binding(12) var fifth: texture_2d<f32>;\nfn surface(in: SurfaceInput) -> Surface { return standard_surface(in); }\n";
    let composed = compose_surface(own, &layout(), &[], SurfaceLighting::Lit).expect("composes");
    let error = SurfaceShader::new(composed, 5).expect_err("no such slot");
    assert!(error.contains("fifth"), "{error}");
}

#[test]
fn a_texture_with_layers_is_an_array_and_says_how_many() {
    let source = "fn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    for (var i = 0u; i < ground_layers; i += 1u) {\n        s.base_color += textureSample(ground, surface_sampler, in.uv, i).rgb;\n    }\n    return s;\n}\n";
    for count in [0, 1, 6, 256] {
        let slots = [
            CustomSlot::picture("noise"),
            CustomSlot::layers("ground", count),
        ];
        let shader = layered(source, &slots, SurfaceLighting::Lit)
            .unwrap_or_else(|e| panic!("{count}: {e}"));
        let text = shader.source();
        assert!(text.contains("@group(1) @binding(8) var noise: texture_2d<f32>;"));
        assert!(text.contains("@group(1) @binding(9) var ground: texture_2d_array<f32>;"));
        assert!(text.contains(&format!("const ground_layers: u32 = {count}u;")));
        let is = [0, 1, 2, 3].map(|slot| shader.slots().is_layered(slot));
        assert_eq!(is, [false, true, false, false]);
    }
    let too_many = [CustomSlot::layers("ground", 257)];
    let error = layered(source, &too_many, SurfaceLighting::Lit).expect_err("past the most");
    assert!(error.contains("257") && error.contains("256"), "{error}");
    assert_eq!(SurfaceShader::standard().slots(), OwnSlots::PICTURES);
}

#[test]
fn the_name_of_a_count_is_taken() {
    let source = "fn surface(in: SurfaceInput) -> Surface { return standard_surface(in); }\n";
    for slots in [
        [
            CustomSlot::layers("ground", 2),
            CustomSlot::picture("ground_layers"),
        ],
        [
            CustomSlot::picture("ground_layers"),
            CustomSlot::layers("ground", 2),
        ],
    ] {
        let error = layered(source, &slots, SurfaceLighting::Lit).expect_err("two of a name");
        assert!(error.contains("\"ground_layers\" is two things"), "{error}");
    }
    // Two pictures of those names are two names.
    let pictures = pictures(&["ground", "ground_layers"]);
    layered(source, &pictures, SurfaceLighting::Lit).expect("valid");
}

#[test]
fn asking_a_texture_how_many_layers_it_has_is_refused() {
    let slots = [CustomSlot::layers("ground", 6)];
    let source = "fn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    s.roughness = f32(textureNumLayers(ground));\n    return s;\n}\n";
    let error = layered(source, &slots, SurfaceLighting::Lit).expect_err("one more, maybe");
    assert!(
        error.contains("wgsl:3:") && error.contains("`<name>_layers`"),
        "{error}"
    );
}

#[test]
fn a_material_binding_its_own_resources_is_refused() {
    let own = "@group(1) @binding(12) var extra: texture_2d<f32>;\nfn surface(in: SurfaceInput) -> Surface { return standard_surface(in); }\n";
    let error = checked(own, &[], SurfaceLighting::Lit).expect_err("its own binding");
    assert!(
        error.contains("extra") && error.contains("engine's"),
        "{error}"
    );
    // One the layout has, but the composer did not declare for it: a
    // custom slot past its named textures.
    let unnamed = "@group(1) @binding(9) var sneaky: texture_2d<f32>;\nfn surface(in: SurfaceInput) -> Surface { return standard_surface(in); }\n";
    assert!(checked(unnamed, &["mask"], SurfaceLighting::Lit).is_err());
}

#[test]
fn the_uniform_block_is_a_multiple_of_16_bytes_for_webgl2() {
    // WebGL2 refuses a uniform binding whose type is not a multiple of 16
    // bytes: a lone f32 or vec2 is 4 or 8 unless the struct is aligned.
    for uniforms in [
        vec![("speed".to_owned(), Uniform::Vec2((0.25, 0.0)))],
        vec![("amount".to_owned(), Uniform::Float(0.5))],
        vec![
            ("a".to_owned(), Uniform::Float(0.5)),
            ("b".to_owned(), Uniform::Vec2((0.0, 0.0))),
            ("c".to_owned(), Uniform::Float(0.0)),
        ],
        vec![],
    ] {
        let uniforms: BTreeMap<String, Uniform> = uniforms.into_iter().collect();
        let layout = Layout::new(&uniforms).expect("fits");
        let source = "fn surface(in: SurfaceInput) -> Surface { return standard_surface(in); }\n";
        let composed =
            compose_surface(source, &layout, &[], SurfaceLighting::Lit).expect("composes");
        let shader = SurfaceShader::new(composed, 0).unwrap_or_else(|e| panic!("{e}"));
        let module = module(shader.source());
        let (_, material) = module
            .global_variables
            .iter()
            .find(|(_, g)| g.name.as_deref() == Some("material"))
            .expect("declared");
        let naga::TypeInner::Struct { span, .. } = module.types[material.ty].inner else {
            panic!("a struct");
        };
        assert_eq!(span as usize, layout.size(), "{uniforms:?}");
        assert_eq!(span % 16, 0);
    }
}

#[test]
fn an_override_is_refused_rather_than_failing_the_pipeline() {
    let source = "override k: f32;\nfn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    s.roughness = k;\n    return s;\n}\n";
    let error = checked(source, &[], SurfaceLighting::Lit).expect_err("an override");
    assert!(error.contains("override"), "{error}");
}

#[test]
fn what_webgl2_cannot_run_is_refused_on_every_platform() {
    // Both validate as WGSL; neither has a GLSL ES 300 form.
    for (source, says) in [
        (
            "fn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    s.roughness = f32(textureNumLevels(base_color_texture));\n    return s;\n}\n",
            "TEXTURE_LEVELS",
        ),
        (
            "fn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    s.roughness = f32(pack4x8unorm(vec4<f32>(s.base_color, 1.0)));\n    return s;\n}\n",
            "WebGL2",
        ),
    ] {
        let error = checked(source, &[], SurfaceLighting::Lit).expect_err("not on WebGL2");
        assert!(error.contains("WebGL2") && error.contains(says), "{error}");
    }
    // The standard surface writes as GLSL ES 300, every entry point.
    assert!(SurfaceShader::new(standard_source(), 0).is_ok());
}

#[test]
fn a_texture_named_as_the_prelude_names_a_thing_is_refused_by_name() {
    for name in [
        "standard",
        "frame",
        "surface_uv",
        "Surface",
        "fs_mask",
        "material",
    ] {
        let error = compose_surface(TINTED, &layout(), &pictures(&[name]), SurfaceLighting::Lit)
            .expect_err("the engine's name");
        assert!(
            error.contains(name) && error.contains("the engine's own shader"),
            "{error}"
        );
    }
    // One the material's own source declares: naga says so at its line.
    let own = "fn mask() {}\n".to_owned() + TINTED;
    let error = checked(&own, &["mask"], SurfaceLighting::Lit).expect_err("a clash");
    assert!(error.contains("wgsl:1:"), "the source's own line: {error}");
}

#[test]
fn a_source_declaring_a_name_of_the_engines_is_told_its_own_line_and_what_to_do() {
    // What 0.7 declares and 0.6 did not: naga shows the engine's line, far
    // under the last of the author's.
    for (own, name) in [
        (
            "fn lamp3d_shadow(at: f32) -> f32 { return at; }",
            "lamp3d_shadow",
        ),
        ("struct Decal3DGpu { at: f32, }", "Decal3DGpu"),
        (
            "const occlusion3d_tolerance = 0.5;",
            "occlusion3d_tolerance",
        ),
    ] {
        let source = format!("// The author's.\n{own}\n{TINTED}");
        let error = checked(&source, &["mask"], SurfaceLighting::Lit).expect_err("taken");
        assert!(error.starts_with("wgsl:2:"), "the author's line: {error}");
        assert!(
            error.contains(&format!("`{name}` is a name the engine's own"))
                && error.contains("call yours something else"),
            "{error}"
        );
    }
    // Twice in the author's own: naga's to say, as it was.
    let twice = format!("fn mine() {{}}\nfn mine() {{}}\n{TINTED}");
    let error = checked(&twice, &["mask"], SurfaceLighting::Lit).expect_err("twice");
    assert!(error.contains("redefinition of `mine`"), "{error}");
}

#[test]
fn the_uniformity_opt_out_is_taken_at_the_top_of_the_source() {
    // The guide's escape hatch for a deliberate branch: a directive must
    // open the module, and the material's source does.
    let source = "diagnostic(off, derivative_uniformity);\nfn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    if in.uv.x > 0.5 {\n        s.base_color = textureSample(base_color_texture, surface_sampler, in.uv).rgb;\n    }\n    return s;\n}\n";
    checked(source, &[], SurfaceLighting::Lit).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn a_custom_surface_may_use_the_names_skinning_could_have_taken() {
    // Skinning's prelude names are prefixed, so a material's own helpers
    // with plain names compose.
    let source = format!(
        "struct SkinIn {{ amount: f32, }}\n\
         struct Joint3D {{ x: vec4<f32>, }}\n\
         struct JointPalette3D {{ joints: array<Joint3D, 2>, }}\n\
         fn joint_palette() -> f32 {{ return 1.0; }}\n\
         fn joint(index: u32) -> f32 {{ return f32(index); }}\n\
         fn skin_blend(skin: SkinIn) -> f32 {{ return skin.amount; }}\n\
         fn skinned_vertex(v: f32) -> f32 {{ return v; }}\n{TINTED}"
    );
    checked(&source, &["mask"], SurfaceLighting::Lit).expect("valid");
}
