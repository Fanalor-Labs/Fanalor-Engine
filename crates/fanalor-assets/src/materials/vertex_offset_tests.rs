//! A custom surface's `vertex_offset()` in the store (#259): its margin
//! read from the `vertex_offset_max` uniform, a bad margin or a broken
//! hook drawn as the standard block with its error, a hook without a
//! margin warned about.

use fanalor_testkit::scratch_root;

use super::*;
use crate::material::VERTEX_OFFSET_MAX;

const STILL: &str =
    "fn surface(in: SurfaceInput) -> Surface {\n    return standard_surface(in);\n}\n";

const SWAY: &str = "fn surface(in: SurfaceInput) -> Surface {\n    return standard_surface(in);\n}\n\nfn vertex_offset(in: VertexInput) -> vec3<f32> {\n    return vec3<f32>(sin(in.time + in.world.x) * material.vertex_offset_max * in.local.y, 0.0, 0.0);\n}\n";

/// The material `m/sway.material.ron` naming `m/sway.wgsl` holding
/// `shader`, with `uniforms` written as RON, loaded.
fn load(shader: &str, uniforms: &str) -> (fanalor_testkit::Scratch, Materials, Handle<Material>) {
    let root = scratch_root();
    let write = |name: &str, text: &str| {
        let at = root.join(name);
        std::fs::create_dir_all(at.parent().expect("a folder")).expect("folders");
        std::fs::write(at, text).expect("written");
    };
    write("m/sway.wgsl", shader);
    write(
        "m/sway.material.ron",
        &format!(
            r#"(version: 1, domain: Surface, shader: "m/sway.wgsl", uniforms: {{{uniforms}}})"#
        ),
    );
    let mut materials = Materials::new(root.path());
    let handle = materials.load(&AssetPath::new("m/sway.material.ron").expect("a path"));
    (root, materials, handle)
}

#[test]
fn a_hook_s_margin_is_its_vertex_offset_max_uniform() {
    let (_root, materials, handle) = load(SWAY, r#""vertex_offset_max": Float(0.3)"#);
    let material = materials.get(handle).expect("loaded");
    assert_eq!(material.error, None);
    assert!(material.warnings.is_empty(), "{:?}", material.warnings);
    let custom = material
        .surface()
        .and_then(|s| s.custom.as_ref())
        .expect("its own shading");
    assert!(custom.shader.moves_vertices());
    assert!(custom.shader.source().contains("return vertex_offset(in);"));
    assert_eq!(custom.vertex_offset_max(), 0.3);
    assert_eq!(VERTEX_OFFSET_MAX, "vertex_offset_max");
}

#[test]
fn without_a_hook_the_margin_is_0_whatever_the_uniform() {
    let still = "fn surface(in: SurfaceInput) -> Surface {\n    var s = standard_surface(in);\n    s.roughness = material.vertex_offset_max;\n    return s;\n}\n";
    let (_root, materials, handle) = load(still, r#""vertex_offset_max": Float(2.0)"#);
    let material = materials.get(handle).expect("loaded");
    assert_eq!(material.error, None);
    let custom = material
        .surface()
        .and_then(|s| s.custom.as_ref())
        .expect("its own shading");
    assert!(!custom.shader.moves_vertices());
    assert_eq!(custom.vertex_offset_max(), 0.0);
}

#[test]
fn without_a_hook_the_uniform_is_any_uniform_of_any_value() {
    // A material that named the uniform before #259, for its own reasons:
    // no margin read, nothing refused.
    let still = "fn surface(in: SurfaceInput) -> Surface {\n    return standard_surface(in);\n}\n// fn vertex_offset is not this material's\n";
    for uniforms in [
        r#""vertex_offset_max": Float(-0.5)"#,
        r#""vertex_offset_max": Vec2((0.5, 0.5))"#,
    ] {
        let (_root, materials, handle) = load(still, uniforms);
        let material = materials.get(handle).expect("loaded");
        assert_eq!(material.error, None, "{uniforms}");
        let custom = material
            .surface()
            .and_then(|s| s.custom.as_ref())
            .expect("its own shading");
        assert_eq!(custom.vertex_offset_max(), 0.0);
    }
}

#[test]
fn a_hook_without_a_margin_is_warned_about_and_drawn() {
    let (_root, materials, handle) = load(&SWAY.replace("material.vertex_offset_max", "0.1"), "");
    let material = materials.get(handle).expect("loaded");
    assert_eq!(material.error, None);
    assert_eq!(material.warnings.len(), 1, "{:?}", material.warnings);
    assert!(material.warnings[0].contains("vertex_offset_max"));
    let custom = material
        .surface()
        .and_then(|s| s.custom.as_ref())
        .expect("drawn with its hook");
    assert!(custom.shader.moves_vertices());
    assert_eq!(custom.vertex_offset_max(), 0.0);
}

#[test]
fn a_margin_that_is_no_float_of_0_or_more_draws_the_standard_block() {
    for uniforms in [
        r#""vertex_offset_max": Float(-0.5)"#,
        r#""vertex_offset_max": Vec2((0.5, 0.5))"#,
    ] {
        let (_root, materials, handle) = load(SWAY, uniforms);
        let material = materials.get(handle).expect("loaded");
        let error = material.error.as_deref().expect("refused");
        assert!(error.contains("vertex_offset_max"), "{error}");
        let surface = material.surface().expect("its standard block");
        assert!(surface.custom.is_none(), "{uniforms}");
    }
    // Not a number at all: 0, said, and drawn.
    let (_root, materials, handle) = load(SWAY, r#""vertex_offset_max": Float(NaN)"#);
    let material = materials.get(handle).expect("loaded");
    assert_eq!(material.error, None);
    let custom = material
        .surface()
        .and_then(|s| s.custom.as_ref())
        .expect("its own shading");
    assert_eq!(custom.vertex_offset_max(), 0.0);
}

#[test]
fn a_broken_hook_draws_the_standard_block_with_its_error_at_its_line() {
    let broken = "fn surface(in: SurfaceInput) -> Surface {\n    return standard_surface(in);\n}\n\nfn vertex_offset(in: VertexInput) -> vec3<f32> {\n    return vec3<f32>(in.nope, 0.0, 0.0);\n}\n";
    let (_root, materials, handle) = load(broken, r#""vertex_offset_max": Float(0.3)"#);
    let material = materials.get(handle).expect("loaded");
    let error = material.error.as_deref().expect("refused");
    assert!(error.contains("nope"), "{error}");
    assert!(
        error.contains("wgsl:6:"),
        "at the file's own line 6: {error}"
    );
    let surface = material.surface().expect("its standard block");
    assert!(surface.custom.is_none());
}

#[test]
fn the_shipped_sway_loads_with_its_hook_and_margin() {
    let root = scratch_root();
    fanalor_testkit::copy_workspace_asset(&root, "materials/sway.material.ron");
    fanalor_testkit::copy_workspace_asset(&root, "materials/sway.wgsl");
    let mut materials = Materials::new(&root);
    let handle = materials.load(&AssetPath::new("materials/sway.material.ron").expect("a path"));
    let material = materials.get(handle).expect("loaded");
    assert_eq!(material.error, None);
    assert!(material.warnings.is_empty(), "{:?}", material.warnings);
    let custom = material
        .surface()
        .and_then(|s| s.custom.as_ref())
        .expect("its own shading");
    assert!(custom.shader.moves_vertices());
    assert_eq!(custom.vertex_offset_max(), 0.4);
}

#[test]
fn writing_a_hook_into_the_wgsl_moves_the_material_on_reload() {
    let (root, mut materials, handle) = load(STILL, r#""vertex_offset_max": Float(0.3)"#);
    let moves = |materials: &Materials| {
        materials
            .get(handle)
            .and_then(|m| m.surface())
            .and_then(|s| s.custom.as_ref())
            .map(|c| (c.shader.moves_vertices(), c.vertex_offset_max()))
    };
    assert_eq!(moves(&materials), Some((false, 0.0)));
    std::fs::write(root.join("m/sway.wgsl"), SWAY).expect("written");
    assert!(materials.reload(&AssetPath::new("m/sway.wgsl").expect("a path")));
    assert_eq!(moves(&materials), Some((true, 0.3)), "the same handle");
    std::fs::write(root.join("m/sway.wgsl"), STILL).expect("written");
    assert!(materials.reload(&AssetPath::new("m/sway.wgsl").expect("a path")));
    assert_eq!(moves(&materials), Some((false, 0.0)));
}
