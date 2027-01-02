//! The smaller levels surfaces read of a picture, through the store: made
//! with a picture loaded for one, asked for later of one loaded without,
//! and kept through a reload and a device made again.
//!
//! Skips itself when no GPU adapter is available.

use std::path::Path;

use fanalor_assets::fanalor_gltf::Limits;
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
fn a_surface_asks_for_what_a_loaded_picture_lacks() {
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
        assert_eq!(textures.revision_of(handle), 0, "the same pixels");
        let texture = textures.get(handle);
        assert!(
            texture.view().texture() == texture.view_for(CUT).texture(),
            "the picture and its first levels are one texture"
        );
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
    textures.finish_levels(&device, &queue, &[(a.clone(), CUT)], &pool);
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
    while textures.awaits_levels() {
        textures.update_levels(&device, &queue, &pool);
    }
    assert!(uses(&textures, "a.png").is_empty(), "the other pixels'");
    textures.load_for(&device, &queue, &a, &[CUT]);
    textures.finish_levels(&device, &queue, &[(a.clone(), CUT)], &pool);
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

fn cut(least: u8) -> TextureUse {
    TextureUse::CutOut { least }
}

/// A frame of a surface reading `path` as `read_as`, as a game's is drawn.
fn frame(
    textures: &mut Textures,
    (device, queue, pool): (&Device, &Queue, &JobPool),
    path: &AssetPath,
    reads: &[TextureUse],
) {
    for &read_as in reads {
        if !textures.is_ready_for(path, read_as) {
            textures.load_for(device, queue, path, &[read_as]);
        }
    }
    if textures.awaits_levels() {
        textures.update_levels(device, queue, pool);
    }
}

/// A dissolve: a new cutoff every frame. It reads the picture once, for the
/// first, and draws through the nearest set there is.
#[test]
fn a_cutoff_in_motion_reads_nothing_and_makes_nothing() {
    let (device, queue) = device_or_skip!();
    for (workers, in_2d_first) in [(0, false), (2, false), (0, true)] {
        let root = scratch_root();
        write(&root, "a.png", 16);
        let a = path("a.png");
        let pool = JobPool::new(workers);
        let gpu = (&device, &queue, &pool);
        let mut textures = store(&device, &queue, &root);
        if in_2d_first {
            textures.load(&device, &queue, &a);
        }
        frame(&mut textures, gpu, &a, &[CUT]);
        assert_eq!(uses(&textures, "a.png"), [CUT]);
        // Gone: a read now would be refused, and the picture with it.
        std::fs::remove_file(root.join("a.png")).expect("removed");
        for step in 0..100 {
            frame(&mut textures, gpu, &a, &[cut(129 + step)]);
            assert_eq!(uses(&textures, "a.png"), [CUT], "frame {step}");
        }
        assert!(!textures.is_ready_for(&a, cut(228)), "nothing was refused");
        // It stops: one set more, and only one.
        write(&root, "a.png", 16);
        let mut frames = 0;
        while !textures.is_ready_for(&a, cut(228)) {
            frame(&mut textures, gpu, &a, &[cut(228)]);
            frames += 1;
            assert!(frames < 10_000, "it comes");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(frames >= 25, "{frames}");
        assert_eq!(uses(&textures, "a.png"), [CUT, cut(228)]);
        frame(&mut textures, gpu, &a, &[cut(228)]);
        assert!(!textures.awaits_levels());
    }
}

/// Cutoffs dragged and let go one after another leave a set each, and the
/// oldest go; a crowd of them at once is drawn through the few there are.
#[test]
fn a_picture_keeps_few_sets_however_many_cutoffs_read_it() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    write(&root, "a.png", 16);
    let a = path("a.png");
    let pool = JobPool::new(0);
    let gpu = (&device, &queue, &pool);
    let mut textures = store(&device, &queue, &root);
    textures.load_for(&device, &queue, &a, &[CUT]);
    for least in 1..12 {
        for _ in 0..40 {
            frame(&mut textures, gpu, &a, &[CUT, cut(least)]);
        }
        let kept = uses(&textures, "a.png");
        assert!(kept.len() <= 4, "{kept:?}");
        assert!(
            kept.contains(&CUT) && kept.contains(&cut(least)),
            "{kept:?}"
        );
    }
    let crowd: Vec<TextureUse> = (100..160).map(cut).collect();
    for _ in 0..200 {
        frame(&mut textures, gpu, &a, &crowd);
        let kept = uses(&textures, "a.png");
        assert!(kept.len() <= 4, "{kept:?}");
    }

    // Pictures to keep, each of another cutoff, have each its own.
    for least in 1..60 {
        textures.finish_levels(&device, &queue, &[(a.clone(), cut(least))], &pool);
        assert!(textures.is_ready_for(&a, cut(least)));
        let kept = uses(&textures, "a.png");
        assert!(kept.len() <= 12, "{kept:?}");
    }
}

#[test]
fn a_picture_to_keep_waits_for_its_own_levels_alone() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    let pool = JobPool::new(2);
    let mut textures = store(&device, &queue, &root);
    for name in ["a.png", "b.png", "c.png"] {
        write(&root, name, 16);
        textures.load(&device, &queue, &path(name));
        textures.load_for(&device, &queue, &path(name), &[CUT]);
    }
    let wanted = [(path("b.png"), CUT), (path("elsewhere.png"), CUT)];
    textures.finish_levels(&device, &queue, &wanted, &pool);
    assert_eq!(uses(&textures, "b.png"), [CUT]);
    for other in ["a.png", "c.png"] {
        assert!(uses(&textures, other).is_empty(), "{other}, later");
    }
    assert!(textures.awaits_levels());
}

#[test]
fn pixels_with_no_file_are_given_their_levels_as_they_are_provided() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    let mut textures = store(&device, &queue, &root);
    let made = path("made/here.png");
    let image = || Ok(fanalor_render::texture::decode_png(&fence(16)).expect("a picture"));
    textures.provide_for(&device, &queue, &made, image(), &[CUT]);
    assert_eq!(uses(&textures, "made/here.png"), [CUT]);
    // Given again, they keep what they had.
    textures.provide(&device, &queue, &made, image());
    assert_eq!(uses(&textures, "made/here.png"), [CUT]);
    assert!(textures.is_ready_for(&made, CUT));
}

/// A model over the default caps, allowed by the store that loads it: its
/// image is read again under the same.
#[test]
fn a_model_s_image_is_read_again_under_the_caps_of_its_load() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    let mut gltf = GltfBuilder::new();
    let inside = gltf.add_image_bytes(&fence(16), "image/png");
    gltf.add_texture(inside);
    for _ in 0..=Limits::DEFAULT.materials {
        gltf.add_material_json("{}".to_owned());
    }
    std::fs::write(root.join("big.glb"), gltf.to_glb()).expect("writes");
    let mut limits = Limits::DEFAULT;
    limits.materials *= 2;

    let mut textures = store(&device, &queue, &root);
    let (mut meshes, mut materials) = (Meshes::new(), Materials::new(&*root));
    let mut models = Models::new(&*root).with_limits(limits);
    let mut sinks = ModelSinks {
        meshes: &mut meshes,
        materials: &mut materials,
        images: Some(ImageSink {
            textures: &mut textures,
            device: &device,
            queue: &queue,
        }),
    };
    models.load(&path("big.glb"), &mut sinks);
    let wanted = [(path("big.glb#Image0"), CUT)];
    textures.finish_levels(&device, &queue, &wanted, &JobPool::new(1));
    assert_eq!(uses(&textures, "big.glb#Image0"), [CUT]);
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
    let wanted = [(image, TextureUse::Translucent)];
    textures.finish_levels(&device, &queue, &wanted, &JobPool::new(1));
    assert_eq!(
        uses(&textures, "m.glb#Image0"),
        [CUT, TextureUse::Translucent]
    );
}
