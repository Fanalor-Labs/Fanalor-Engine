//! The smaller levels surfaces read of a picture, through the store: made
//! with a picture loaded for one, asked for later of one loaded without,
//! and kept through a reload and a device made again.
//!
//! Skips itself when no GPU adapter is available.

use std::path::Path;

use fanalor_assets::{
    AssetPath, DecodedTexture, ImageSink, Materials, Meshes, ModelSinks, Models, Textures,
};
use fanalor_jobs::JobPool;
use fanalor_render::texture::{self, TextureUse};
use fanalor_render::wgpu::{Device, Queue};
use fanalor_testkit::gltf::GltfBuilder;
use fanalor_testkit::{headless_device, png_bytes_with, scratch_root};

const CUT: TextureUse = TextureUse::CutOut { least: 128 };

macro_rules! device_or_skip {
    () => {
        match headless_device() {
            Some(pair) => pair,
            None => {
                eprintln!("no GPU adapter; skipping");
                return;
            }
        }
    };
}

fn path(name: &str) -> AssetPath {
    AssetPath::new(name).expect("valid")
}

/// A picture with gaps, so that what its alpha is read as matters.
fn fence(side: u32) -> Vec<u8> {
    png_bytes_with(side, side, |x, _| {
        let alpha = if x % 3 == 0 { 255 } else { 0 };
        [90, 60, 30, alpha]
    })
}

fn write(root: &Path, name: &str, side: u32) {
    std::fs::write(root.join(name), fence(side)).expect("writes");
}

fn store(device: &Device, queue: &Queue, root: &Path) -> Textures {
    Textures::new(device, queue, &texture::bind_group_layout(device), root)
}

fn uses(textures: &Textures, name: &str) -> Vec<TextureUse> {
    let handle = textures.by_path_handle(&path(name)).expect("loaded");
    textures.get(handle).level_uses().collect()
}

#[test]
fn a_picture_has_the_levels_it_is_loaded_for_and_none_otherwise() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    for name in ["flat.png", "one.png", "two.png", "ahead.png"] {
        write(&root, name, 16);
    }
    let mut textures = store(&device, &queue, &root);
    textures.load(&device, &queue, &path("flat.png"));
    assert!(uses(&textures, "flat.png").is_empty(), "2D's");

    let wanted = [
        ("one.png", TextureUse::Color),
        ("two.png", CUT),
        ("missing.png", TextureUse::Normal),
        ("two.png", TextureUse::Data),
    ];
    let pool = JobPool::new(2);
    let wanted = wanted.map(|(name, read_as)| (path(name), read_as));
    assert!(!textures.is_ready_for(&wanted[0].0, wanted[0].1));
    textures.load_all_for(&device, &queue, wanted.clone(), &pool);
    assert_eq!(uses(&textures, "one.png"), [TextureUse::Color]);
    assert_eq!(uses(&textures, "two.png"), [CUT, TextureUse::Data]);
    assert!(
        !textures.awaits_levels(),
        "made with them, not read a second time"
    );
    for (path, read_as) in &wanted {
        assert!(textures.is_ready_for(path, *read_as), "{path:?}");
    }

    // Decoded on a worker, as a scene coming in over frames does.
    let decoded = DecodedTexture::decode_for(&root, path("ahead.png"), &[CUT]);
    textures.admit_decoded(&device, &queue, decoded);
    assert_eq!(uses(&textures, "ahead.png"), [CUT]);
}

#[test]
fn a_surface_asks_for_what_a_loaded_picture_lacks_and_2d_sees_no_change() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    write(&root, "a.png", 16);
    write(&root, "b.png", 16);
    for workers in [0, 2] {
        let mut textures = store(&device, &queue, &root);
        let pool = JobPool::new(workers);
        let (a, b) = (path("a.png"), path("b.png"));
        let handle = textures.load(&device, &queue, &a);
        textures.load(&device, &queue, &b);
        let (view, bound) = (
            textures.get(handle).view().clone(),
            textures.bind_group(handle).clone(),
        );
        for (path, read_as) in [(&a, CUT), (&a, TextureUse::Normal), (&a, CUT), (&b, CUT)] {
            assert!(!textures.is_ready_for(path, read_as));
            assert_eq!(
                textures.load_for(&device, &queue, path, &[read_as]),
                textures.by_path_handle(path).expect("loaded")
            );
        }
        // A call brings in one picture at most.
        let mut calls = 0;
        while textures.awaits_levels() {
            let before = uses(&textures, "a.png").len() + uses(&textures, "b.png").len();
            textures.update_levels(&device, &queue, &pool);
            let after = uses(&textures, "a.png").len() + uses(&textures, "b.png").len();
            assert!(after - before <= 2);
            calls += 1;
            assert!(calls < 10_000, "they come");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(calls >= 2, "two pictures, {workers} workers: {calls}");
        assert_eq!(uses(&textures, "a.png"), [CUT, TextureUse::Normal]);
        assert_eq!(uses(&textures, "b.png"), [CUT]);
        assert!(textures.get(handle).view() == &view, "what 2D samples");
        assert!(textures.bind_group(handle) == &bound);
        assert_eq!(textures.revision_of(handle), 0);
    }
}

#[test]
fn what_cannot_be_made_is_not_tried_again_until_the_picture_changes() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    write(&root, "a.png", 16);
    let a = path("a.png");
    let pool = JobPool::new(1);
    let mut textures = store(&device, &queue, &root);
    textures.load(&device, &queue, &a);
    std::fs::remove_file(root.join("a.png")).expect("removed");
    textures.load_for(&device, &queue, &a, &[CUT]);
    textures.finish_levels(&device, &queue, &pool);
    assert!(uses(&textures, "a.png").is_empty());
    assert!(textures.is_ready_for(&a, CUT), "as ready as it gets");
    textures.load_for(&device, &queue, &a, &[CUT]);
    assert!(!textures.awaits_levels());

    write(&root, "a.png", 32);
    assert!(textures.reload(&device, &queue, &a));
    assert!(!textures.is_ready_for(&a, CUT));
    // Asked of these pixels, and others come before they are made.
    textures.load_for(&device, &queue, &a, &[CUT]);
    write(&root, "a.png", 8);
    assert!(textures.reload(&device, &queue, &a));
    textures.finish_levels(&device, &queue, &pool);
    assert!(uses(&textures, "a.png").is_empty(), "the other pixels'");
    textures.load_for(&device, &queue, &a, &[CUT]);
    textures.finish_levels(&device, &queue, &pool);
    assert_eq!(uses(&textures, "a.png"), [CUT]);
}

#[test]
fn a_reload_and_a_new_device_keep_the_levels_it_had() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    write(&root, "a.png", 16);
    let a = path("a.png");
    let mut textures = store(&device, &queue, &root);
    let handle = textures.load_for(&device, &queue, &a, &[CUT, TextureUse::Data]);
    write(&root, "a.png", 32);
    assert!(textures.reload(&device, &queue, &a));
    assert_eq!(textures.get(handle).width(), 32);
    assert_eq!(uses(&textures, "a.png"), [CUT, TextureUse::Data]);

    let (device, queue) = device_or_skip!();
    let layout = texture::bind_group_layout(&device);
    textures.recreate(&device, &queue, &layout, &JobPool::new(1));
    assert_eq!(uses(&textures, "a.png"), [CUT, TextureUse::Data]);
    assert!(!textures.awaits_levels());
}

/// A cutoff dragged in the editor asks for a set of levels at every step;
/// those left behind go, those still asked for stay.
#[test]
fn levels_nobody_asks_for_any_more_are_let_go() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    write(&root, "a.png", 16);
    let a = path("a.png");
    let pool = JobPool::new(0);
    let mut textures = store(&device, &queue, &root);
    textures.load_for(&device, &queue, &a, &[CUT]);
    for least in 1..40 {
        let dragged = TextureUse::CutOut { least };
        assert!(textures.is_ready_for(&a, CUT), "another material's");
        textures.load_for(&device, &queue, &a, &[dragged]);
        textures.update_levels(&device, &queue, &pool);
        assert!(textures.is_ready_for(&a, dragged));
    }
    let kept = uses(&textures, "a.png");
    assert!(kept.len() <= 12, "{kept:?}");
    assert!(kept.contains(&CUT) && kept.contains(&TextureUse::CutOut { least: 39 }));
}

#[test]
fn a_model_s_images_come_with_the_levels_its_materials_read() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    write(&root, "beside.png", 16);
    let mut gltf = GltfBuilder::new();
    let inside = gltf.add_image_bytes(&fence(16), "image/png");
    let beside = gltf.add_image_uri("beside.png");
    let (inside, beside) = (gltf.add_texture(inside), gltf.add_texture(beside));
    let material = gltf.add_material_json(format!(
        r#"{{"alphaMode":"MASK","pbrMetallicRoughness":{{"baseColorTexture":{{"index":{inside}}},
        "metallicRoughnessTexture":{{"index":{beside}}}}},
        "normalTexture":{{"index":{beside}}},"occlusionTexture":{{"index":{beside}}}}}"#
    ));
    gltf.add_quad(Some(material));
    std::fs::write(root.join("m.glb"), gltf.to_glb()).expect("writes");

    let mut textures = store(&device, &queue, &root);
    let (mut meshes, mut materials) = (Meshes::new(), Materials::new(&*root));
    let mut models = Models::new(&*root);
    let mut sinks = ModelSinks {
        meshes: &mut meshes,
        materials: &mut materials,
        images: Some(ImageSink {
            textures: &mut textures,
            device: &device,
            queue: &queue,
        }),
    };
    models.load(&path("m.glb"), &mut sinks);
    assert_eq!(uses(&textures, "m.glb#Image0"), [CUT], "a cutoff of 0.5");
    assert_eq!(
        uses(&textures, "beside.png"),
        [TextureUse::Data, TextureUse::Normal]
    );

    // Another material reads the model's own image as something else: its
    // bytes are taken from the model again.
    let image = path("m.glb#Image0");
    textures.load_for(&device, &queue, &image, &[TextureUse::Translucent]);
    textures.finish_levels(&device, &queue, &JobPool::new(1));
    assert_eq!(
        uses(&textures, "m.glb#Image0"),
        [CUT, TextureUse::Translucent]
    );
}
