use fanalor_assets::Textures;
use fanalor_ecs::World;
use fanalor_render::Renderer;
use fanalor_scene::{Collider3D, ColliderShape3D, MeshInstance3D};
use fanalor_testkit::gltf::GltfBuilder;

use super::*;

#[test]
fn a_scene_change_lets_go_of_models_no_instance_names() {
    let Some(renderer) = Renderer::headless(16, 16) else {
        eprintln!("no adapter: skipping");
        return;
    };
    let root = fanalor_testkit::scratch_root();
    let mut builder = GltfBuilder::new();
    builder.add_quad(None);
    std::fs::create_dir_all(root.join("models")).expect("folder");
    for name in ["kept", "gone"] {
        std::fs::write(root.join(format!("models/{name}.gltf")), builder.to_gltf())
            .expect("written");
    }
    let kept = AssetPath::new("models/kept.gltf").expect("valid");
    let gone = AssetPath::new("models/gone.gltf").expect("valid");
    let device = renderer.context().device().clone();
    let queue = renderer.context().queue().clone();
    let mut textures = Textures::new(&device, &queue, renderer.texture_layout(), root.path());
    let mut materials = Materials::new(root.path());
    let mut world = World::new();
    let mut world3d = World3D::default();
    let mut instances = Vec::new();
    for model in [&kept, &gone] {
        let part = AssetPath::new(&format!("{}#Mesh0/Primitive0", model.as_str())).expect("valid");
        let entity = world.spawn();
        world.insert(entity, MeshInstance3D::new(MeshPath::File(part)));
        instances.push(entity);
    }
    world3d.resolve_models(
        &world,
        &mut materials,
        Some(ImageSink {
            textures: &mut textures,
            device: &device,
            queue: &queue,
        }),
    );
    assert!(world3d.has_model(&kept) && world3d.has_model(&gone));
    let gone_part = AssetPath::new("models/gone.gltf#Mesh0/Primitive0").expect("valid");
    let meshes = world3d.meshes.as_mut().expect("made");
    assert!(!meshes.resolve(&MeshPath::File(gone_part.clone())).missing);

    world.despawn(instances[1]);
    assert_eq!(world3d.forget_unused_models(&[&world], true), 1);
    assert!(world3d.has_model(&kept));
    assert!(!world3d.has_model(&gone));
    assert!(
        world3d.models.seen.is_empty(),
        "every path is judged afresh"
    );
    let meshes = world3d.meshes.as_mut().expect("made");
    assert!(
        meshes.resolve(&MeshPath::File(gone_part)).missing,
        "its triangles left"
    );

    // Named again, it is read again.
    let entity = world.spawn();
    world.insert(
        entity,
        MeshInstance3D::new(MeshPath::File(
            AssetPath::new("models/gone.gltf#Mesh0/Primitive0").expect("valid"),
        )),
    );
    world3d.resolve_models(
        &world,
        &mut materials,
        Some(ImageSink {
            textures: &mut textures,
            device: &device,
            queue: &queue,
        }),
    );
    assert!(world3d.has_model(&gone));
}

#[test]
fn with_no_renderer_a_model_only_drawn_after_a_scene_change_is_let_go() {
    let root = fanalor_testkit::scratch_root();
    let mut builder = GltfBuilder::new();
    builder.add_quad(None);
    std::fs::create_dir_all(root.join("models")).expect("folder");
    std::fs::write(root.join("models/wall.gltf"), builder.to_gltf()).expect("written");
    let wall = AssetPath::new("models/wall.gltf").expect("valid");
    let part = MeshPath::File(AssetPath::new("models/wall.gltf#Mesh0/Primitive0").expect("valid"));
    let mut materials = Materials::new(root.path());
    let mut world = World::new();
    let mut world3d = World3D::default();

    // Scene 1 collides with the wall: loaded with no renderer.
    let solid = world.spawn();
    world.insert(
        solid,
        Collider3D::new(ColliderShape3D::Mesh {
            mesh: part.clone(),
            convex: false,
        }),
    );
    world3d.resolve_models(&world, &mut materials, None);
    assert!(world3d.has_model(&wall));

    // Scene 2 only draws it: nothing there needs its triangles.
    world.despawn(solid);
    let drawn = world.spawn();
    world.insert(drawn, MeshInstance3D::new(part));
    assert_eq!(world3d.forget_unused_models(&[&world], false), 1);
    assert!(!world3d.has_model(&wall));
    world3d.resolve_models(&world, &mut materials, None);
    assert!(!world3d.has_model(&wall), "not read again headless");
}
