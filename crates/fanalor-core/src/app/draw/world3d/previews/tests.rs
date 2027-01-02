use fanalor_assets::{AssetPath, CustomImages, CustomTexturePath, StandardFile, SurfaceSource};
use fanalor_render::read_rgba8;
use fanalor_render::render3d::TextureSpace;

use super::*;

fn gold() -> SurfaceSource {
    StandardFile {
        base_color: [1.0, 0.77, 0.34, 1.0],
        metallic: 1.0,
        roughness: 0.3,
        ..StandardFile::default()
    }
    .resolve()
    .expect("a surface")
}

#[test]
fn a_preview_is_drawn_once_lit_on_a_sphere_and_again_when_it_changes() {
    let Some(mut renderer) = Renderer::headless(64, 64) else {
        eprintln!("no adapter: skipping");
        return;
    };
    let root = fanalor_testkit::scratch_root();
    let device = renderer.context().device().clone();
    let queue = renderer.context().queue().clone();
    let mut textures = Textures::new(&device, &queue, renderer.texture_layout(), root.path());
    let mut meshes = Meshes::new();
    let mut previews = SurfacePreviews::default();
    let jobs = JobPool::new(0);
    let mut ids = 0;
    let mut register = |_: &RenderTarget| {
        ids += 1;
        TextureId::User(ids)
    };
    let freed = std::cell::RefCell::new(Vec::new());
    let mut free = |id: TextureId| freed.borrow_mut().push(id);
    let size = 96;
    assert_eq!(
        previews.ask("gold", size, &gold()),
        None,
        "no id the first frame"
    );
    let drawn = previews.draw(
        &mut renderer,
        &mut textures,
        &mut meshes,
        &mut register,
        &mut free,
        &jobs,
    );
    assert_eq!(drawn, 1);
    assert_eq!(
        previews.ask("gold", size, &gold()),
        Some(TextureId::User(1))
    );
    assert_eq!(
        previews.draw(
            &mut renderer,
            &mut textures,
            &mut meshes,
            &mut register,
            &mut free,
            &jobs,
        ),
        0,
        "unchanged: not drawn again"
    );
    let target = previews.target("gold", size).expect("drawn");
    let rgba = read_rgba8(renderer.context(), target.texture(), size, size)
        .expect("the GPU hands the copy back");
    if let Some(dir) = std::env::var_os("FANALOR_SHOT_DIR") {
        image::save_buffer(
            std::path::Path::new(&dir).join("surface-preview.png"),
            &rgba,
            size,
            size,
            image::ColorType::Rgba8,
        )
        .expect("the picture is written");
    }
    let at = |x: u32, y: u32| {
        let i = ((y * size + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    };
    // The corner is transparent, for the panel to show through; the
    // sphere is opaque and gold, brighter toward the light, upper left.
    assert_eq!(at(2, 2)[3], 0, "{:?}", at(2, 2));
    let middle = at(size / 2, size / 2);
    assert_eq!(middle[3], 255);
    let lit = (size / 2 - size / 6..size / 2)
        .flat_map(|y| (size / 2 - size / 6..size / 2).map(move |x| (x, y)))
        .map(|(x, y)| at(x, y)[0])
        .max()
        .unwrap_or(0);
    let shade = at(size / 2 + size / 4, size / 2 + size / 4);
    assert!(lit > shade[0] + 60, "lit {lit}, shade {shade:?}");
    assert!(middle[0] >= middle[2], "gold, not blue: {middle:?}");
    // Rougher: drawn again.
    let rough = SurfaceSource {
        standard: fanalor_render::render3d::StandardSurface {
            roughness: 0.9,
            ..gold().standard
        },
        ..gold()
    };
    previews.ask("gold", size, &rough);
    assert_eq!(
        previews.draw(
            &mut renderer,
            &mut textures,
            &mut meshes,
            &mut register,
            &mut free,
            &jobs,
        ),
        1
    );
    // No longer asked for: kept a while, then let go with its id.
    for _ in 0..KEEP_DRAWS {
        previews.draw(
            &mut renderer,
            &mut textures,
            &mut meshes,
            &mut register,
            &mut free,
            &jobs,
        );
    }
    assert!(
        previews.target("gold", size).is_some(),
        "kept {KEEP_DRAWS} draws"
    );
    assert!(freed.borrow().is_empty());
    previews.draw(
        &mut renderer,
        &mut textures,
        &mut meshes,
        &mut register,
        &mut free,
        &jobs,
    );
    assert!(previews.target("gold", size).is_none(), "let go");
    assert_eq!(*freed.borrow(), [TextureId::User(1)]);
}

#[test]
fn a_preview_is_drawn_again_when_a_layer_of_its_fourth_texture_changes() {
    let Some(mut renderer) = Renderer::headless(64, 64) else {
        eprintln!("no adapter: skipping");
        return;
    };
    let root = fanalor_testkit::scratch_root();
    let device = renderer.context().device().clone();
    let queue = renderer.context().queue().clone();
    let mut textures = Textures::new(&device, &queue, renderer.texture_layout(), root.path());
    let mut meshes = Meshes::new();
    let mut previews = SurfacePreviews::default();
    let jobs = JobPool::new(0);
    let mut source = gold();
    let image = |name: &str| {
        fanalor_testkit::write_png(root.path(), name, 2, 2);
        Some(AssetPath::new(name).expect("a path"))
    };
    for nth in 0..4 {
        source.textures.custom.push(CustomTexturePath {
            name: format!("t{nth}"),
            images: match nth {
                3 => CustomImages::Layers(vec![image("t3.png"), image("t4.png")]),
                _ => CustomImages::Picture(image(&format!("t{nth}.png"))),
            },
            space: TextureSpace::Color,
        });
    }
    let mut draw = |textures: &mut Textures| {
        previews.ask("ground", 32, &source);
        let mut register = |_: &RenderTarget| TextureId::User(1);
        previews.draw(
            &mut renderer,
            textures,
            &mut meshes,
            &mut register,
            &mut |_| {},
            &jobs,
        )
    };
    assert_eq!(draw(&mut textures), 1);
    assert_eq!(draw(&mut textures), 0, "unchanged");
    let layer = AssetPath::new("t4.png").expect("a path");
    fanalor_testkit::write_png_rgba(root.path(), "t4.png", 2, 2, [0, 0, 255, 255]);
    assert!(textures.reload(&device, &queue, &layer));
    assert_eq!(draw(&mut textures), 1, "its layer is another");
    assert_eq!(draw(&mut textures), 0);
}
