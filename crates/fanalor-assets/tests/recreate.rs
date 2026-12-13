//! Every texture made again on a second device, as after a lost one
//! (decision d158): each under the handle it had, from its source — a file
//! read again, a render texture made again from its file, a generated
//! texture from the copy of its pixels — and the checker, marked broken,
//! where there is no source: a file gone, a model's image until it is
//! provided again.

use fanalor_assets::{AssetPath, Textures};
use fanalor_jobs::JobPool;
use fanalor_render::texture::DecodedImage;
use fanalor_testkit::{headless_device, scratch_root, write_png};

/// Set to `1`, a machine with no GPU adapter fails the test instead of
/// skipping it.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("valid")
}

#[test]
fn every_texture_comes_back_under_its_handle_on_a_new_device() {
    let (Some((device, queue)), Some((device2, queue2))) = (headless_device(), headless_device())
    else {
        assert!(
            std::env::var_os(REQUIRE_GPU).is_none(),
            "{REQUIRE_GPU} is set and there is no GPU adapter"
        );
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let root = scratch_root();
    write_png(&root, "hero.png", 4, 4);
    write_png(&root, "gone.png", 2, 2);
    std::fs::write(
        root.join("map.rendertexture.ron"),
        "(version: 1, width: 16, height: 8)",
    )
    .expect("writing the render texture file");

    let layout = fanalor_render::texture::bind_group_layout(&device);
    let mut textures = Textures::new(&device, &queue, &layout, &root);
    let hero = textures.load(&device, &queue, &path("hero.png"));
    let gone = textures.load(&device, &queue, &path("gone.png"));
    let missing = textures.load(&device, &queue, &path("missing.png"));
    let glyphs = textures.insert_generated(&device, &queue, "glyphs", &[0, 255, 0, 255], 1, 1);
    assert!(textures.replace(
        &device,
        &queue,
        glyphs,
        "glyphs",
        &[0, 255, 0, 255].repeat(6),
        2,
        3
    ));
    let image = DecodedImage {
        rgba: vec![0, 0, 255, 255],
        width: 1,
        height: 1,
    };
    let model_image = path("models/crate.glb#Image0");
    let provided = textures.provide(&device, &queue, &model_image, Ok(image.clone()));
    let map = textures.load(&device, &queue, &path("map.rendertexture.ron"));
    let count = textures.len();
    assert!(textures.is_broken(missing), "a missing file is the checker");
    assert!(!textures.is_broken(gone), "gone.png loaded before it went");

    std::fs::remove_file(root.join("gone.png")).expect("removing gone.png");
    device.destroy();
    let layout2 = fanalor_render::texture::bind_group_layout(&device2);
    let jobs = JobPool::new(2);
    let checkers = textures.recreate(&device2, &queue2, &layout2, &jobs);

    assert_eq!(
        checkers, 3,
        "gone.png, missing.png and the model's image are the checker"
    );
    assert_eq!(textures.len(), count, "no handle added or lost");
    assert_eq!(textures.by_path_handle(&path("hero.png")), Some(hero));
    assert_eq!(
        (textures.get(hero).width(), textures.get(hero).height()),
        (4, 4)
    );
    assert!(!textures.is_broken(hero), "hero.png read again");
    assert_eq!(
        (textures.get(glyphs).width(), textures.get(glyphs).height()),
        (2, 3),
        "the generated texture as last replaced"
    );
    assert!(textures.is_broken(gone), "a file gone is the checker now");
    assert!(textures.is_broken(missing));
    assert!(textures.is_broken(provided), "until its model provides it");
    let target = textures
        .render_texture(map)
        .expect("a render texture still");
    assert_eq!((target.picture.width(), target.picture.height()), (16, 8));

    let again = textures.provide(&device2, &queue2, &model_image, Ok(image));
    assert_eq!(again, provided, "provided again under the same handle");
    assert!(!textures.is_broken(provided), "and real pixels again");
}
