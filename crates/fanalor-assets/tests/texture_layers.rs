//! Textures with layers through the store: shared by what names the same
//! files, made ahead of a frame or behind it, a cutoff in motion drawn through
//! another's, and let go when nothing names them. What they look like is
//! `fanalor-core`'s `layers3d.rs`.
//!
//! Skips itself when no GPU adapter is available.

use std::path::Path;

use fanalor_assets::{AssetPath, TextureLayers, Textures};
use fanalor_jobs::JobPool;
use fanalor_render::texture::{self, TextureUse};
use fanalor_render::wgpu::{Device, Queue};
use fanalor_testkit::gltf::GltfBuilder;
use fanalor_testkit::{headless_device, png_bytes, scratch_root};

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

fn write(root: &Path, name: &str, side: u32) {
    std::fs::write(root.join(name), png_bytes(side, side, [90, 60, 30, 255])).expect("writes");
}

fn store(device: &Device, queue: &Queue, root: &Path) -> Textures {
    Textures::new(device, queue, &texture::bind_group_layout(device), root)
}

fn of(names: &[&str], read_as: TextureUse) -> TextureLayers {
    TextureLayers {
        images: names.iter().map(|name| Some(path(name))).collect(),
        read_as,
    }
}

const fn cut(least: u8) -> TextureUse {
    TextureUse::CutOut { least }
}

#[test]
fn the_same_files_read_as_the_same_are_one_texture_as_large_as_the_first() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    write(&root, "a.png", 8);
    write(&root, "b.png", 32);
    let mut textures = store(&device, &queue, &root);
    let pool = JobPool::new(2);
    let mut ground = of(&["a.png", "b.png", "gone.png"], TextureUse::Color);
    ground.images.push(None);
    assert!(!textures.has_layers(&ground.images, ground.read_as));
    assert!(textures.layers(&ground.images, ground.read_as).is_none());
    textures.load_layers(&device, &queue, [ground.clone(), ground.clone()], &pool);
    assert!(textures.has_layers(&ground.images, ground.read_as));
    assert!(!textures.awaits_levels(), "made there and then");
    let made = textures.layers(&ground.images, ground.read_as);
    let made = made.expect("made");
    assert_eq!((made.width(), made.height(), made.layers()), (8, 8, 4));
    assert!(
        textures.by_path_handle(&path("a.png")).is_none(),
        "no texture of its own"
    );
    // The other way round it is another, of the other's size.
    let other = of(&["b.png", "a.png"], TextureUse::Data);
    textures.load_layers(&device, &queue, [other.clone()], &pool);
    let made = textures.layers(&other.images, other.read_as).expect("made");
    assert_eq!((made.width(), made.layers()), (32, 2));
    // None of them there: a checker's size, as a picture that is missing.
    let none = of(&["gone.png"], TextureUse::Color);
    textures.load_layers(&device, &queue, [none.clone()], &pool);
    let made = textures.layers(&none.images, none.read_as).expect("made");
    assert_eq!((made.width(), made.layers()), (8, 1));
}

/// A scene that loads over frames: a layer a unit, here with no worker, where
/// the unit is the decode.
#[test]
fn a_texture_made_ahead_comes_in_a_layer_at_a_time() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    let names: Vec<String> = (0..8).map(|i| format!("{i}.png")).collect();
    names.iter().for_each(|name| write(&root, name, 16));
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let ground = of(&names, TextureUse::Color);
    for pool in [JobPool::new(0), JobPool::new(2)] {
        let mut textures = store(&device, &queue, &root);
        textures.load_ahead(ground.clone());
        textures.load_ahead(ground.clone());
        let mut came = 0;
        while let Some(one) = textures.continue_ahead(&device, &queue, &ground, &pool) {
            came += usize::from(one);
            assert!(
                came == 8 || !textures.has_layers(&ground.images, ground.read_as),
                "nothing half made is drawn"
            );
            if !one {
                std::thread::yield_now();
            }
        }
        assert_eq!(came, 8);
        assert!(textures.has_layers(&ground.images, ground.read_as));
        assert!(!textures.awaits_levels());
        // There already: nothing to make ahead.
        textures.load_ahead(ground.clone());
        assert!(!textures.awaits_levels());
    }
}

/// A frame of a scene that loads goes on with its texture by what the load may
/// spend, and not once more by the update every frame ends with; one the load
/// leaves behind is the updates' to finish.
#[test]
fn a_frame_of_a_load_makes_one_layer() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    write(&root, "a.png", 8);
    let ground = of(&["a.png"; 8], TextureUse::Color);
    let pool = JobPool::new(0);
    let mut textures = store(&device, &queue, &root);
    let end_of_frame = |textures: &mut Textures| {
        textures.sweep_layers(|_| true);
        if textures.awaits_levels() {
            textures.update_levels(&device, &queue, &pool);
        }
    };
    textures.load_ahead(ground.clone());
    let mut frames = 0;
    while textures
        .continue_ahead(&device, &queue, &ground, &pool)
        .is_some()
    {
        end_of_frame(&mut textures);
        frames += 1;
    }
    assert_eq!(frames, 8, "a layer a frame");
    assert!(textures.has_layers(&ground.images, ground.read_as));

    let left = of(&["a.png"; 3], TextureUse::Color);
    textures.load_ahead(left.clone());
    (0..600).for_each(|_| end_of_frame(&mut textures));
    assert!(!textures.has_layers(&left.images, left.read_as), "its own");
    (0..10).for_each(|_| end_of_frame(&mut textures));
    assert!(textures.has_layers(&left.images, left.read_as), "finished");
}

#[test]
fn a_cutoff_in_motion_draws_through_the_nearest_and_gets_its_own_when_it_stops() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    write(&root, "a.png", 8);
    let pool = JobPool::new(0);
    let mut textures = store(&device, &queue, &root);
    let leaf = |least| of(&["a.png", "a.png"], cut(least));
    textures.load_layers(&device, &queue, [leaf(10)], &pool);
    let drawn = |textures: &Textures, least| {
        let of = leaf(least);
        let layers = textures.layers(&of.images, of.read_as);
        layers.expect("something to draw").read_as()
    };
    let frame = |textures: &mut Textures, least| {
        let of = leaf(least);
        if !textures.has_layers(&of.images, of.read_as) {
            textures.load_layers(&device, &queue, [of], &pool);
        }
        textures.sweep_layers(|_| true);
        if textures.awaits_levels() {
            textures.update_levels(&device, &queue, &pool);
        }
    };
    for least in 11..=70 {
        frame(&mut textures, least);
        assert_eq!(drawn(&textures, least), cut(10), "{least}: in motion");
    }
    for _ in 0..40 {
        frame(&mut textures, 70);
    }
    assert_eq!(drawn(&textures, 70), cut(70), "its own");
    assert_eq!(drawn(&textures, 20), cut(10), "and the old one kept");
    // As a colour it stands in for the cutoffs, never for numbers.
    let of = leaf(0);
    assert!(textures.layers(&of.images, TextureUse::Data).is_none());
    assert!(textures.layers(&of.images, TextureUse::Color).is_some());
    // A picture that must come out the same whatever was before it.
    textures.finish_layers(&device, &queue, [leaf(200)], &pool);
    assert_eq!(drawn(&textures, 200), cut(200));
}

#[test]
fn what_nothing_asks_for_or_names_is_let_go() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    write(&root, "a.png", 4);
    let pool = JobPool::new(0);
    let mut textures = store(&device, &queue, &root);
    let (named, edited) = (
        of(&["a.png"], TextureUse::Color),
        of(&["a.png", "a.png"], TextureUse::Color),
    );
    textures.load_layers(&device, &queue, [named.clone(), edited.clone()], &pool);
    let frames = |textures: &mut Textures, frames: u32| {
        for _ in 0..frames {
            textures.sweep_layers(|images| images == named.images);
        }
    };
    let there =
        |textures: &Textures, of: &TextureLayers| textures.layers(&of.images, of.read_as).is_some();
    frames(&mut textures, 500);
    assert!(there(&textures, &edited), "some seconds");
    frames(&mut textures, 500);
    assert!(!there(&textures, &edited));
    assert!(there(&textures, &named), "a material names it");
}

#[test]
fn an_image_inside_a_model_is_a_layer_as_a_file_is() {
    let (device, queue) = device_or_skip!();
    let root = scratch_root();
    write(&root, "a.png", 4);
    let model = |side| {
        let mut gltf = GltfBuilder::new();
        let image = gltf.add_image_bytes(&png_bytes(side, side, [1, 2, 3, 255]), "image/png");
        let texture = gltf.add_texture(image);
        let material = gltf.add_material_json(format!(
            r#"{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":{texture}}}}}}}"#
        ));
        gltf.add_quad(Some(material));
        std::fs::write(root.join("m.glb"), gltf.to_glb()).expect("writes");
    };
    model(2);
    let pool = JobPool::new(0);
    let mut textures = store(&device, &queue, &root);
    let ground = of(&["m.glb#Image0", "a.png"], TextureUse::Color);
    textures.load_layers(&device, &queue, [ground.clone()], &pool);
    let side = |textures: &Textures| {
        let made = textures.layers(&ground.images, ground.read_as);
        made.expect("made").width()
    };
    assert_eq!(side(&textures), 2);
    // The model changed: the layer with it, and here the size of them all.
    model(16);
    assert!(textures.reload(&device, &queue, &path("m.glb")));
    assert!(!textures.has_layers(&ground.images, ground.read_as));
    assert_eq!(side(&textures), 2, "drawn as it was meanwhile");
    textures.load_layers(&device, &queue, [ground.clone()], &pool);
    while textures.awaits_levels() {
        textures.update_levels(&device, &queue, &pool);
    }
    assert!(textures.has_layers(&ground.images, ground.read_as));
    assert_eq!(side(&textures), 16);
    // A file in none of them changes nothing.
    assert!(!textures.reload(&device, &queue, &path("other.png")));
}
