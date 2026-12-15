//! A name read for collision among its siblings and the model's render
//! meshes: Blender's numbering kept, a name a sibling holds left as the
//! file's, a render mesh's own collision meshes standing for it, and the
//! fitted shapes' edges — a flat box, a capsule as its scale leaves it.

use fanalor_assets::fanalor_gltf::{self, Limits};
use fanalor_assets::{ModelColliders, ModelImport};
use fanalor_render::glam::Vec3;
use fanalor_testkit::gltf::GltfBuilder;

use super::{block, gltf, named, shape, spawn};
use crate::{ColliderShape3D, MeshInstance3D};

const UNIT: ([f32; 3], [f32; 3]) = ([-0.5; 3], [0.5; 3]);

/// `nodes` as top nodes, each a unit box.
fn units(nodes: &[&str]) -> String {
    let nodes: Vec<(&str, [f32; 3], [f32; 3])> =
        nodes.iter().map(|&n| (n, UNIT.0, UNIT.1)).collect();
    gltf(&nodes)
}

fn triangles(shape: Option<ColliderShape3D>) -> bool {
    matches!(shape, Some(ColliderShape3D::Mesh { convex: false, .. }))
}

#[test]
fn blenders_numbered_duplicates_are_read_and_keep_their_number() {
    let (world, warnings) = spawn(
        &units(&["Wall-col.001", "Wall-col1", "Wall-col_2"]),
        &ModelImport::default(),
    );

    assert!(warnings.is_empty(), "{warnings:?}");
    for name in ["Wall.001", "Wall1", "Wall_2"] {
        let wall = named(&world, name);
        assert!(world.get::<MeshInstance3D>(wall).is_some(), "{name} drawn");
        assert!(triangles(shape(&world, name).map(|c| c.shape)), "{name}");
    }
}

#[test]
fn a_name_a_sibling_holds_stays_the_files_and_still_collides() {
    let (world, _) = spawn(
        &units(&[
            "Wall-col",
            "Wall",
            "UCX_Crate",
            "Crate",
            "Rock-col",
            "Rock-convcol",
        ]),
        &ModelImport::default(),
    );

    // `Wall` is the plain sibling's: the `-col` node keeps its name.
    assert!(triangles(shape(&world, "Wall-col").map(|c| c.shape)));
    assert!(shape(&world, "Wall").is_none());
    let hull = named(&world, "UCX_Crate");
    assert!(world.get::<MeshInstance3D>(hull).is_none());
    assert!(matches!(
        shape(&world, "UCX_Crate").map(|c| c.shape),
        Some(ColliderShape3D::Mesh { convex: true, .. })
    ));
    assert!(world
        .get::<MeshInstance3D>(named(&world, "Crate"))
        .is_some());
    // The first to strip to `Rock` takes it; the second keeps its own.
    assert!(triangles(shape(&world, "Rock").map(|c| c.shape)));
    assert!(matches!(
        shape(&world, "Rock-convcol").map(|c| c.shape),
        Some(ColliderShape3D::Mesh { convex: true, .. })
    ));
}

#[test]
fn a_render_mesh_with_its_own_collision_meshes_takes_no_generated_one() {
    let import = ModelImport {
        colliders: ModelColliders::Mesh,
        ..ModelImport::default()
    };
    let (world, warnings) = spawn(
        &units(&[
            "Arch",
            "UCX_Arch_01",
            "ucx_ARCH_02",
            "Pillar",
            "UBX_Pillar",
            "Plain",
            "USP_Lone",
        ]),
        &import,
    );

    // The arch's two hulls, in any case, stand for it: the opening between
    // them stays open.
    assert!(
        shape(&world, "Arch").is_none(),
        "no triangles over the arch"
    );
    assert!(shape(&world, "Arch_01").is_some() && shape(&world, "ARCH_02").is_some());
    assert!(shape(&world, "Pillar").is_none(), "its box stands for it");
    assert!(matches!(
        shape(&world, "UBX_Pillar").map(|c| c.shape),
        Some(ColliderShape3D::Box { .. })
    ));
    assert!(triangles(shape(&world, "Plain").map(|c| c.shape)));
    // `USP_Lone` pairs with nothing: still a sphere, not drawn, said once.
    let lone = named(&world, "Lone");
    assert!(world.get::<MeshInstance3D>(lone).is_none());
    assert!(matches!(
        shape(&world, "Lone").map(|c| c.shape),
        Some(ColliderShape3D::Sphere { .. })
    ));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("1 UCX_, UBX_"), "{warnings:?}");
}

#[test]
fn a_flat_ubx_mesh_is_given_thickness_and_said() {
    let nodes = [("Floor", [-1.0, 0.0, -1.0], [1.0, 0.0, 1.0])];
    let mut gltf = gltf(&nodes);
    gltf = gltf.replace(r#""name":"Floor""#, r#""name":"UBX_Floor""#);
    let (world, warnings) = spawn(&gltf, &ModelImport::default());

    match shape(&world, "Floor").map(|c| c.shape) {
        Some(ColliderShape3D::Box { half_extents }) => {
            assert_eq!(half_extents, Vec3::new(1.0, 0.005, 1.0));
        }
        other => panic!("{other:?}"),
    }
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("1 UBX_ node(s) have a flat mesh")),
        "{warnings:?}"
    );
}

#[test]
fn a_capsule_stands_or_lies_as_its_nodes_scale_leaves_it() {
    let mut builder = GltfBuilder::new();
    // Thin, but scaled ten times in x: it lies.
    let post = block(&mut builder, "Post", [-0.2, -1.0, -0.2], [0.2, 1.0, 0.2]);
    builder.add_node_json(format!(
        r#"{{"name":"UCP_Post","mesh":{post},"scale":[10,1,1]}}"#
    ));
    // Squat, but scaled three times in y: it stands.
    let stub = block(&mut builder, "Stub", [-0.5, -0.4, -0.5], [0.5, 0.4, 0.5]);
    builder.add_node_json(format!(
        r#"{{"name":"UCP_Stub","mesh":{stub},"scale":[1,3,1]}}"#
    ));
    let (world, warnings) = spawn(&builder.to_gltf(), &ModelImport::default());

    assert!(matches!(
        shape(&world, "Post").map(|c| c.shape),
        Some(ColliderShape3D::Mesh { convex: true, .. })
    ));
    match shape(&world, "Stub").map(|c| c.shape) {
        Some(ColliderShape3D::Capsule {
            half_height,
            radius,
        }) => assert!((half_height - 0.4).abs() < 1e-5 && (radius - 0.5).abs() < 1e-5),
        other => panic!("{other:?}"),
    }
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("1 UCP_ node(s) are wider")),
        "{warnings:?}"
    );
}

#[test]
fn the_count_from_names_is_of_the_scenes_tree_alone() {
    let mut builder = GltfBuilder::new();
    let mesh = block(&mut builder, "Box", UNIT.0, UNIT.1);
    builder.add_node_json(format!(r#"{{"name":"UBX_Kept","mesh":{mesh}}}"#));
    builder.add_node_json(format!(r#"{{"name":"UBX_Left","mesh":{mesh}}}"#));
    // The scene lists the first alone: the second is outside its tree.
    let text = builder.to_gltf();
    let text = text.replace(
        r#""scenes":[{"nodes":[0,1]}]"#,
        r#""scenes":[{"nodes":[0]}]"#,
    );
    assert!(text.contains(r#""nodes":[0]}"#), "{text}");
    let outline = fanalor_gltf::outline(text.as_bytes(), &Limits::DEFAULT).expect("ok");

    assert_eq!(outline.nodes.len(), 2);
    assert_eq!(crate::model::colliders_from_names(&outline), 1);
}
