//! A model loaded with no device (stage 166): its meshes and materials go
//! into their stores and its images wait; a device arriving later uploads
//! them without touching a mesh. The device half skips itself when no GPU
//! adapter is available.

use fanalor_assets::{AssetPath, ImageSink, Materials, MeshPath, Meshes, ModelSinks, Models};
use fanalor_testkit::gltf::GltfBuilder;
use fanalor_testkit::{headless_device, png_bytes, scratch_root};

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a path")
}

/// A quad whose material's base colour is an image inside the file.
fn painted_quad() -> Vec<u8> {
    let mut builder = GltfBuilder::new();
    let image = builder.add_image_bytes(&png_bytes(4, 4, [200, 100, 50, 255]), "image/png");
    let texture = builder.add_texture(image);
    let material = builder.add_material_json(format!(
        r#"{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":{texture}}}}}}}"#
    ));
    builder.add_quad(Some(material));
    builder.to_glb()
}

/// [`painted_quad`] with a second image, its emissive texture.
fn glowing_quad() -> Vec<u8> {
    let mut builder = GltfBuilder::new();
    let paint = builder.add_image_bytes(&png_bytes(4, 4, [200, 100, 50, 255]), "image/png");
    let glow = builder.add_image_bytes(&png_bytes(4, 4, [255, 255, 0, 255]), "image/png");
    let paint = builder.add_texture(paint);
    let glow = builder.add_texture(glow);
    let material = builder.add_material_json(format!(
        r#"{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":{paint}}}}},
        "emissiveTexture":{{"index":{glow}}},"emissiveFactor":[1,1,1]}}"#
    ));
    builder.add_quad(Some(material));
    builder.to_glb()
}

#[test]
fn a_model_loads_without_a_device_and_takes_its_images_when_one_arrives() {
    let root = scratch_root();
    std::fs::create_dir_all(root.join("models")).expect("folder");
    std::fs::write(root.join("models/quad.glb"), painted_quad()).expect("written");
    let model = path("models/quad.glb");
    let part = MeshPath::File(path("models/quad.glb#Mesh0/Primitive0"));
    let mut meshes = Meshes::new();
    let mut materials = Materials::new(root.path());
    let mut models = Models::new(root.path());

    let handle = {
        let mut sinks = ModelSinks {
            meshes: &mut meshes,
            materials: &mut materials,
            images: None,
        };
        models.load(&model, &mut sinks)
    };
    let asset = models.get(handle).expect("current");
    assert_eq!(asset.error, None);
    assert!(asset.images.is_empty(), "no image without a device");
    assert_eq!(asset.materials.len(), 1, "its material is CPU data");
    assert!(models.awaits_images(&model));
    assert_eq!(
        meshes.data_of(&part).map(|data| data.indices.len()),
        Some(6),
        "its triangles are in the store"
    );

    // Read again with no device: new triangles, the images still waiting.
    let loaded = meshes.revision_of(&part).expect("stored");
    {
        let mut sinks = ModelSinks {
            meshes: &mut meshes,
            materials: &mut materials,
            images: None,
        };
        assert_eq!(models.reload(&model, &mut sinks), vec![handle]);
    }
    let reloaded = meshes.revision_of(&part).expect("stored");
    assert_ne!(reloaded, loaded, "a reload is new triangles");
    assert!(models.awaits_images(&model));

    // With no adapter: let go of, it waits for nothing.
    let Some((device, queue)) = headless_device() else {
        assert!(models.unload(&model, &mut meshes));
        assert!(!models.awaits_images(&model));
        eprintln!("no GPU adapter; skipping the device half");
        return;
    };
    let layout = fanalor_render::texture::bind_group_layout(&device);
    let mut textures = fanalor_assets::Textures::new(&device, &queue, &layout, root.path());
    let mut sinks = ModelSinks {
        meshes: &mut meshes,
        materials: &mut materials,
        images: Some(ImageSink {
            textures: &mut textures,
            device: &device,
            queue: &queue,
        }),
    };
    assert_eq!(models.install_images(&mut sinks), 1);
    assert_eq!(models.install_images(&mut sinks), 0, "installed once");
    let asset = models.get(handle).expect("current");
    assert_eq!(asset.images.len(), 1);
    assert!(!textures.is_broken(asset.images[0]));
    assert!(!models.awaits_images(&model));
    assert_eq!(
        meshes.revision_of(&part),
        Some(reloaded),
        "the images leave the meshes alone"
    );
}

#[test]
fn a_reload_with_no_device_drops_the_images_a_file_no_longer_has() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let root = scratch_root();
    std::fs::create_dir_all(root.join("models")).expect("folder");
    std::fs::write(root.join("models/quad.glb"), painted_quad()).expect("written");
    let model = path("models/quad.glb");
    let layout = fanalor_render::texture::bind_group_layout(&device);
    let mut textures = fanalor_assets::Textures::new(&device, &queue, &layout, root.path());
    let mut meshes = Meshes::new();
    let mut materials = Materials::new(root.path());
    let mut models = Models::new(root.path());
    let handle = models.load(
        &model,
        &mut ModelSinks {
            meshes: &mut meshes,
            materials: &mut materials,
            images: Some(ImageSink {
                textures: &mut textures,
                device: &device,
                queue: &queue,
            }),
        },
    );
    assert_eq!(models.get(handle).expect("current").images.len(), 1);

    // Saved again without its image, and read with no device: nothing to
    // wait for, and no handle to an image the file no longer has.
    let mut bare = GltfBuilder::new();
    bare.add_quad(None);
    std::fs::write(root.join("models/quad.glb"), bare.to_glb()).expect("written");
    let mut sinks = ModelSinks {
        meshes: &mut meshes,
        materials: &mut materials,
        images: None,
    };
    assert_eq!(models.reload(&model, &mut sinks), vec![handle]);
    assert!(models.get(handle).expect("current").images.is_empty());
    assert!(!models.awaits_images(&model));
}

#[test]
fn a_file_edited_while_its_images_waited_is_installed_whole() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("no GPU adapter; skipping");
        return;
    };
    let root = scratch_root();
    std::fs::create_dir_all(root.join("models")).expect("folder");
    std::fs::write(root.join("models/quad.glb"), painted_quad()).expect("written");
    let model = path("models/quad.glb");
    let part = MeshPath::File(path("models/quad.glb#Mesh0/Primitive0"));
    let mut meshes = Meshes::new();
    let mut materials = Materials::new(root.path());
    let mut models = Models::new(root.path());
    let handle = models.load(
        &model,
        &mut ModelSinks {
            meshes: &mut meshes,
            materials: &mut materials,
            images: None,
        },
    );
    let loaded = meshes.revision_of(&part).expect("stored");

    // Saved with a second image and no watcher to say so: its material
    // now names two, so the model is read whole when the device comes.
    std::fs::write(root.join("models/quad.glb"), glowing_quad()).expect("written");
    let layout = fanalor_render::texture::bind_group_layout(&device);
    let mut textures = fanalor_assets::Textures::new(&device, &queue, &layout, root.path());
    let mut sinks = ModelSinks {
        meshes: &mut meshes,
        materials: &mut materials,
        images: Some(ImageSink {
            textures: &mut textures,
            device: &device,
            queue: &queue,
        }),
    };
    assert_eq!(models.install_images(&mut sinks), 1);
    assert_eq!(models.get(handle).expect("current").images.len(), 2);
    assert!(!models.awaits_images(&model));
    assert_ne!(
        meshes.revision_of(&part),
        Some(loaded),
        "the file changed, so its meshes are read again"
    );
}
