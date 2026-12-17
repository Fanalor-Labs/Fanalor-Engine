//! The pictures drawn on the GPU, by their pixels: a half-transparent
//! sprite's colour straight again, a model's colour at the centre with
//! clear corners, a surface material's sphere and a sprite material's
//! quad the same. Skipped without an adapter unless
//! `FANALOR_REQUIRE_GPU=1`.

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_testkit::gltf::GltfBuilder;

use super::helpers::{assets, session, sprite_prefab};
use crate::app::draw::thumbnails::SIZE;

/// The pixel at `(x, y)` of a thumbnail.
fn pixel(rgba: &[u8], x: u32, y: u32) -> [u8; 4] {
    let at = ((y * SIZE + x) * 4) as usize;
    [rgba[at], rgba[at + 1], rgba[at + 2], rgba[at + 3]]
}

/// Whether `a` is `b` within `by` on every channel.
fn near(a: [u8; 4], b: [u8; 4], by: u8) -> bool {
    (0..4).all(|i| a[i].abs_diff(b[i]) <= by)
}

/// Every corner pixel clear.
fn corners_clear(rgba: &[u8]) -> bool {
    let far = SIZE - 1;
    [(0, 0), (far, 0), (0, far), (far, far)]
        .into_iter()
        .all(|(x, y)| pixel(rgba, x, y)[3] == 0)
}

/// The centre pixel.
fn centre(rgba: &[u8]) -> [u8; 4] {
    pixel(rgba, SIZE / 2, SIZE / 2)
}

#[test]
fn a_half_transparent_sprite_is_kept_in_its_straight_colour() {
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    let path = sprite_prefab(&assets, "prefabs/glass.prefab.ron", [1.0, 0.0, 0.0, 0.5]);
    let Some(mut session) = session(&assets) else {
        return;
    };
    let rgba = session
        .app_mut()
        .draw_world_thumbnail(&path)
        .expect("drawn");
    // Premultiplied, its red would be half its light: 188 in sRGB.
    assert!(
        near(centre(&rgba), [255, 0, 0, 128], 3),
        "{:?}",
        centre(&rgba)
    );
}

/// `models/flat.gltf`: a quad of the unlit `color`.
fn unlit_quad(assets: &Path, color: [f32; 3]) -> AssetPath {
    let [r, g, b] = color;
    let mut builder = GltfBuilder::new();
    builder.uses("KHR_materials_unlit");
    let material = builder.add_material_json(format!(
        r#"{{"pbrMetallicRoughness":{{"baseColorFactor":[{r},{g},{b},1.0]}},"extensions":{{"KHR_materials_unlit":{{}}}}}}"#
    ));
    builder.add_quad(Some(material));
    std::fs::create_dir_all(assets.join("models")).expect("the folder");
    std::fs::write(assets.join("models/flat.gltf"), builder.to_gltf()).expect("written");
    AssetPath::new("models/flat.gltf").expect("valid")
}

#[test]
fn a_model_fills_the_centre_in_its_colour_and_leaves_the_corners_clear() {
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    let path = unlit_quad(&assets, [0.0, 1.0, 0.0]);
    let Some(mut session) = session(&assets) else {
        return;
    };
    let rgba = session
        .app_mut()
        .draw_world_thumbnail(&path)
        .expect("drawn");
    // Tone-mapped (AgX), so green, not pure green.
    let [r, g, b, a] = centre(&rgba);
    assert!(
        a == 255 && g > 150 && g > r.max(b) + 100,
        "{:?}",
        [r, g, b, a]
    );
    assert!(corners_clear(&rgba));
}

#[test]
fn a_surface_material_is_shown_on_a_sphere() {
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    std::fs::create_dir_all(assets.join("materials")).expect("the folder");
    std::fs::write(
        assets.join("materials/red.material.ron"),
        "(version: 1, domain: Surface, standard: (base_color: (1.0, 0.0, 0.0, 1.0)))",
    )
    .expect("written");
    let path = AssetPath::new("materials/red.material.ron").expect("valid");
    let Some(mut session) = session(&assets) else {
        return;
    };
    let rgba = session
        .app_mut()
        .draw_material_thumbnail(&path)
        .expect("drawn");
    let [r, g, b, a] = centre(&rgba);
    assert!(a == 255 && r > 60 && r > 2 * g.max(b), "{:?}", [r, g, b, a]);
    assert!(corners_clear(&rgba), "round, so its corners are clear");
}

#[test]
fn a_sprite_material_is_shown_on_a_quad() {
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    std::fs::create_dir_all(assets.join("materials")).expect("the folder");
    std::fs::write(
        assets.join("materials/blue.wgsl"),
        "fn fragment(in: Fragment) -> vec4<f32> {\n    return vec4<f32>(0.0, 0.0, 1.0, 1.0);\n}\n",
    )
    .expect("written");
    std::fs::write(
        assets.join("materials/blue.material.ron"),
        r#"(version: 1, shader: "materials/blue.wgsl", uniforms: {})"#,
    )
    .expect("written");
    let path = AssetPath::new("materials/blue.material.ron").expect("valid");
    let Some(mut session) = session(&assets) else {
        return;
    };
    let rgba = session
        .app_mut()
        .draw_material_thumbnail(&path)
        .expect("drawn");
    assert!(
        near(centre(&rgba), [0, 0, 255, 255], 3),
        "{:?}",
        centre(&rgba)
    );
}
