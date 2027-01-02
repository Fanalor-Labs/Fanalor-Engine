//! The guide's *Textures with layers* (docs/guide/13-3d.md), as a reader would
//! type it: its textures read and its shaders composed and checked as a
//! material's are as it loads.

use fanalor_assets::{check_custom, compose_custom, MaterialFile};

/// The chapter, its lines ended by `\n` whatever the checkout gave it (Git for
/// Windows converts them).
fn guide() -> String {
    include_str!("../../../docs/guide/13-3d.md").replace("\r\n", "\n")
}

/// The first block of `language` after `mark`, and the guide after it.
fn block<'a>(guide: &'a str, mark: &str, language: &str) -> (&'a str, &'a str) {
    let (_, after) = guide.split_once(mark).expect("the guide's words");
    let (_, after) = after
        .split_once(&format!("```{language}\n"))
        .expect("a block");
    after.split_once("```").expect("its end")
}

/// `textures` and `body` as a material's file and shader, composed and checked.
fn compose(textures: &str, body: &str) -> Result<(), String> {
    let file = format!("(version: 1, domain: Surface, shader: \"materials/x.wgsl\", {textures})");
    let file: MaterialFile = ron::from_str(&file).map_err(|e| e.to_string())?;
    let shader = format!(
        "fn surface(in: SurfaceInput) -> Surface {{\n    var s = standard_surface(in);\n{body}    return s;\n}}\n"
    );
    let (composed, _) = compose_custom(&shader, &file.uniforms, &file.textures, file.lighting)?;
    check_custom(composed, file.textures.len()).map(|_| ())
}

#[test]
fn the_guide_s_textures_with_layers_are_read_as_it_says() {
    let guide = guide();
    let (textures, after) = block(&guide, "### Textures with layers", "ron");
    let (body, _) = block(after, "", "wgsl");
    let body = format!("{body}s.base_color = rock + last;\n");
    compose(textures, &body).expect("the first example");
}

#[test]
fn the_guide_s_material_of_seven_is_refused_before_and_composes_after() {
    let guide = guide();
    let (textures, after) = block(&guide, "**From eight textures to layers.**", "ron");
    let (body, after) = block(after, "", "wgsl");
    let refused = compose(textures, body).expect_err("seven textures");
    assert!(refused.contains("Layers(Color, ["), "{refused}");
    assert!(refused.contains("\"Textures with layers\""), "{refused}");
    let (textures, after) = block(after, "After:", "ron");
    let (body, _) = block(after, "", "wgsl");
    compose(textures, body).expect("the example after");
}
