//! Stage 174: a model's nodes named for collision — Godot's suffixes,
//! Unreal's prefixes — make their own colliders, drawn or not, named
//! without the suffix or prefix; `collision_names: false` reads them as
//! plain nodes. How names meet their siblings and render meshes:
//! [`siblings`].

use fanalor_assets::fanalor_gltf::{self, Limits};
use fanalor_assets::{AssetPath, MeshPath, ModelColliders, ModelImport};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_testkit::gltf::{primitive, GltfBuilder};

use super::{model_path, part, registry, spawned};
use crate::prefab::{self, Prefab};
use crate::{Collider3D, ColliderShape3D, MeshInstance3D, Name, Transform3D};

/// The twelve nodes of the acceptance file, and each one's box: least and
/// greatest corner of its mesh, about its node.
const NODES: [(&str, [f32; 3], [f32; 3]); 12] = [
    ("Wall-col", [-2.0, 0.0, -0.1], [2.0, 3.0, 0.1]),
    ("Rock-convcol", [-0.5, 0.0, -0.4], [0.6, 0.7, 0.5]),
    ("Floor-colonly", [-5.0, -0.2, -5.0], [5.0, 0.0, 5.0]),
    ("Hull-convcolonly", [-1.0, 0.0, -1.0], [1.0, 1.0, 1.0]),
    ("Crate", [-0.5, 0.0, -0.5], [0.5, 1.0, 0.5]),
    ("UCX_Crate_01", [-0.5, 0.0, -0.5], [0.5, 0.5, 0.5]),
    ("UCX_Crate_02", [-0.5, 0.5, -0.5], [0.5, 1.0, 0.5]),
    ("UBX_Box", [-0.3, 0.1, -0.2], [0.5, 0.9, 0.4]),
    ("USP_Ball", [0.75, 1.25, -0.25], [1.25, 1.75, 0.25]),
    ("UCP_Pole", [-0.2, 0.0, -0.15], [0.2, 2.0, 0.15]),
    ("UCP_Beam", [-3.0, -0.25, -0.25], [3.0, 0.25, 0.25]),
    ("Plain", [0.0; 3], [1.0; 3]),
];

/// A box's corners and its twelve triangles as a mesh called `name`.
fn block(builder: &mut GltfBuilder, name: &str, min: [f32; 3], max: [f32; 3]) -> usize {
    let corners: Vec<[f32; 3]> = (0..8)
        .map(|i| {
            let pick = |k: usize| if i & (1 << k) == 0 { min[k] } else { max[k] };
            [pick(0), pick(1), pick(2)]
        })
        .collect();
    let positions = builder.add_positions(&corners);
    let indices = builder.add_indices(&[
        1, 3, 7, 1, 7, 5, 0, 4, 6, 0, 6, 2, 2, 6, 7, 2, 7, 3, 0, 1, 5, 0, 5, 4, 4, 5, 7, 4, 7, 6,
        0, 2, 3, 0, 3, 1,
    ]);
    builder.add_mesh(
        name,
        &[primitive(&[("POSITION", positions)], Some(indices), None)],
    )
}

/// A glTF of `nodes`, each with its own box mesh, each at x = 3 × its
/// place in the list.
fn gltf(nodes: &[(&str, [f32; 3], [f32; 3])]) -> String {
    let mut builder = GltfBuilder::new();
    for (i, (name, min, max)) in nodes.iter().enumerate() {
        let mesh = block(&mut builder, name, *min, *max);
        let x = 3.0 * i as f32;
        builder.add_node_json(format!(
            r#"{{"name":"{name}","mesh":{mesh},"translation":[{x},0,0]}}"#
        ));
    }
    builder.to_gltf()
}

/// `gltf` placed with `import`: the spawned world and what was warned.
fn spawn(gltf: &str, import: &ModelImport) -> (World, Vec<String>) {
    let outline = fanalor_gltf::outline(gltf.as_bytes(), &Limits::DEFAULT).expect("outlined");
    let model = AssetPath::new("models/named.gltf").expect("valid");
    let registry = registry();
    let (file, warnings) =
        crate::model::records::scene_file_and_warnings(&model, &outline, &[], import, &registry)
            .expect("a scene file");
    let mut world = World::new();
    prefab::spawn(
        &mut world,
        &registry,
        &Prefab::new(file).expect("current").with_source(model),
        Transform3D::default(),
    )
    .expect("spawns");
    (world, warnings)
}

/// The entity named `name`.
fn named(world: &World, name: &str) -> Entity {
    world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == name)
        .map(|(entity, _)| entity)
        .unwrap_or_else(|| panic!("no {name}"))
}

/// The model's parts that draw, and those that collide without drawing.
fn drawn_and_collider_only(world: &World) -> (usize, usize) {
    let drawn = world.query::<MeshInstance3D>().count();
    let only = world
        .query::<Collider3D>()
        .filter(|(entity, _)| world.get::<MeshInstance3D>(*entity).is_none())
        .count();
    (drawn, only)
}

fn shape(world: &World, name: &str) -> Option<Collider3D> {
    world.get::<Collider3D>(named(world, name)).cloned()
}

#[test]
fn acceptance_1_named_nodes_make_their_colliders_and_are_drawn_or_not() {
    let (world, warnings) = spawn(&gltf(&NODES), &ModelImport::default());

    assert_eq!(
        drawn_and_collider_only(&world),
        (4, 8),
        "drawn, collider-only"
    );
    for drawn in ["Wall", "Rock", "Crate", "Plain"] {
        assert!(
            world.get::<MeshInstance3D>(named(&world, drawn)).is_some(),
            "{drawn}"
        );
    }
    let mesh = |name: &str| match shape(&world, name).map(|c| c.shape) {
        Some(ColliderShape3D::Mesh { mesh, convex }) => (mesh, convex),
        other => panic!("{name}: {other:?}"),
    };
    // A drawn node's collider names the mesh it draws.
    let (wall, convex) = mesh("Wall");
    assert!(!convex);
    assert_eq!(
        Some(&wall),
        world
            .get::<MeshInstance3D>(named(&world, "Wall"))
            .map(|m| &m.mesh)
    );
    assert!(mesh("Rock").1, "-convcol is a hull");
    assert!(!mesh("Floor").1, "-colonly is triangles");
    assert!(mesh("Hull").1, "-convcolonly is a hull");
    assert!(mesh("Crate_01").1 && mesh("Crate_02").1, "UCX_ is a hull");
    assert!(shape(&world, "Crate").is_none() && shape(&world, "Plain").is_none());

    // The fitted shapes, against the box of the file's own vertices.
    let model = fanalor_gltf::parse(gltf(&NODES).as_bytes(), &Limits::DEFAULT, &mut |_, _| {
        Err("no files".to_owned())
    })
    .expect("read");
    let vertex_box = |index: usize| {
        let points = &model.meshes[index].primitives[0].positions;
        let least = points
            .iter()
            .fold(Vec3::INFINITY, |a, p| a.min(Vec3::from(*p)));
        let most = points
            .iter()
            .fold(Vec3::NEG_INFINITY, |a, p| a.max(Vec3::from(*p)));
        ((least + most) / 2.0, (most - least) / 2.0)
    };
    let close = |a: Vec3, b: Vec3| (a - b).abs().max_element() < 1e-5;
    let (centre, half) = vertex_box(7);
    match shape(&world, "Box") {
        Some(Collider3D {
            shape: ColliderShape3D::Box { half_extents },
            offset,
        }) => {
            assert!(close(half_extents, half), "{half_extents} vs {half}");
            assert!(close(offset, centre), "{offset} vs {centre}");
        }
        other => panic!("UBX_Box: {other:?}"),
    }
    let (centre, half) = vertex_box(8);
    match shape(&world, "Ball") {
        Some(Collider3D {
            shape: ColliderShape3D::Sphere { radius },
            offset,
        }) => {
            // Round the bounds' corners.
            assert!((radius - half.length()).abs() < 1e-5, "{radius}");
            assert!(close(offset, centre), "{offset}");
        }
        other => panic!("USP_Ball: {other:?}"),
    }
    match shape(&world, "Pole").map(|c| c.shape) {
        Some(ColliderShape3D::Capsule {
            half_height,
            radius,
        }) => {
            assert!((half_height - 1.0).abs() < 1e-5 && (radius - 0.2).abs() < 1e-5);
        }
        other => panic!("UCP_Pole: {other:?}"),
    }
    assert!(mesh("Beam").1, "a capsule lying along x is a hull");
    let lying: Vec<&String> = warnings
        .iter()
        .filter(|w| w.contains("a capsule stands"))
        .collect();
    assert_eq!(lying.len(), 1, "{warnings:?}");
    assert!(lying[0].contains("1 UCP_"), "{warnings:?}");
    // The crate's hulls pair with it; the box, ball, pole and beam name no
    // render mesh, and say so once.
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(
        warnings.iter().any(|w| w.contains("4 UCX_, UBX_")),
        "{warnings:?}"
    );

    // Named without the suffix or prefix; the record keeps the node's path.
    for stripped in ["Wall", "Floor", "Crate_01"] {
        named(&world, stripped);
    }
    assert_eq!(part(&world, "Floor-colonly"), named(&world, "Floor"));
    assert_eq!(part(&world, "UCX_Crate_01"), named(&world, "Crate_01"));
}

#[test]
fn acceptance_1_suffixes_and_prefixes_match_in_any_case() {
    let nodes = [
        ("Rock-CONVCOL", [-0.5; 3], [0.5; 3]),
        ("ubx_Box", [-0.5; 3], [0.5; 3]),
    ];
    let (world, warnings) = spawn(&gltf(&nodes), &ModelImport::default());

    assert!(matches!(
        shape(&world, "Rock").map(|c| c.shape),
        Some(ColliderShape3D::Mesh { convex: true, .. })
    ));
    // Unreal's Interchange importer finds its prefixes in any case.
    let boxed = named(&world, "Box");
    assert!(matches!(
        world.get::<Collider3D>(boxed).map(|c| &c.shape),
        Some(ColliderShape3D::Box { .. })
    ));
    assert!(world.get::<MeshInstance3D>(boxed).is_none());
    assert_eq!(warnings.len(), 1, "no render mesh `Box`: {warnings:?}");
}

#[test]
fn acceptance_1_names_turned_off_make_no_collider_and_draw_every_node() {
    let import = ModelImport {
        collision_names: false,
        ..ModelImport::default()
    };
    let (world, warnings) = spawn(&gltf(&NODES), &import);

    assert_eq!(world.query::<Collider3D>().count(), 0, "colliders");
    assert_eq!(drawn_and_collider_only(&world), (12, 0));
    named(&world, "UCX_Crate_01");
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn named_nodes_take_their_own_collider_and_the_setting_takes_the_rest() {
    let import = ModelImport {
        colliders: ModelColliders::Convex,
        ..ModelImport::default()
    };
    let (world, _) = spawn(&gltf(&NODES), &import);

    // The plain node is a hull now; the crate collides by its own
    // `UCX_Crate_NN` hulls alone, as Unreal's custom collision replaces
    // the generated; the named ones are as named.
    assert!(matches!(
        shape(&world, "Plain").map(|c| c.shape),
        Some(ColliderShape3D::Mesh { convex: true, .. })
    ));
    assert!(shape(&world, "Crate").is_none(), "its hulls stand for it");
    assert!(matches!(
        shape(&world, "Wall").map(|c| c.shape),
        Some(ColliderShape3D::Mesh { convex: false, .. })
    ));
    assert!(matches!(
        shape(&world, "Box").map(|c| c.shape),
        Some(ColliderShape3D::Box { .. })
    ));
    let outline = fanalor_gltf::outline(gltf(&NODES).as_bytes(), &Limits::DEFAULT).expect("ok");
    assert_eq!(crate::model::colliders_from_names(&outline), 10);
}

#[test]
fn a_named_node_with_no_mesh_or_two_primitives_is_said_and_split() {
    let mut builder = GltfBuilder::new();
    builder.add_node_json(r#"{"name":"UBX_Nothing"}"#);
    // A second primitive under a `-colonly` node: a child record, no draw.
    let positions = builder.add_positions(&[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let indices = builder.add_indices(&[0, 1, 2]);
    let two = builder.add_mesh(
        "Pair",
        &[
            primitive(&[("POSITION", positions)], Some(indices), None),
            primitive(&[("POSITION", positions)], Some(indices), None),
        ],
    );
    builder.add_node_json(format!(r#"{{"name":"Pair-colonly","mesh":{two}}}"#));
    builder.add_node_json(format!(r#"{{"name":"UBX_Twin","mesh":{two}}}"#));
    let (world, warnings) = spawn(&builder.to_gltf(), &ModelImport::default());

    // No mesh; no render mesh for `Nothing` or `Twin` either; and the
    // twin's triangle is flat, its box given a thickness.
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    assert!(warnings
        .iter()
        .any(|w| w.contains("1 UBX_ node(s) have a flat mesh")));
    assert!(warnings
        .iter()
        .any(|w| w.contains("1 node(s) named for collision have no mesh")));
    assert!(warnings.iter().any(|w| w.contains("2 UCX_, UBX_")));
    assert!(world.get::<Collider3D>(named(&world, "Nothing")).is_none());
    // `Pair-colonly`: a collider per primitive, the second on a child.
    let meshes: Vec<MeshPath> = world
        .query::<Collider3D>()
        .filter_map(|(_, c)| match &c.shape {
            ColliderShape3D::Mesh { mesh, .. } => Some(mesh.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(meshes.len(), 2, "{meshes:?}");
    assert_eq!(world.query::<MeshInstance3D>().count(), 0);
    // `UBX_Twin`: one box round both primitives.
    assert!(matches!(
        shape(&world, "Twin").map(|c| c.shape),
        Some(ColliderShape3D::Box { .. })
    ));
}

#[test]
fn turning_names_off_and_saving_redraws_an_open_instance() {
    let root = fanalor_testkit::scratch_root();
    std::fs::create_dir_all(root.join("models")).expect("the folder");
    std::fs::write(root.join(model_path().as_str()), gltf(&NODES)).expect("written");
    let (mut prefabs, mut world, _) = spawned(&root);
    assert_eq!(drawn_and_collider_only(&world), (4, 8));

    let off = ModelImport {
        collision_names: false,
        ..ModelImport::default()
    };
    crate::model::write_import(&root, &model_path(), &off).expect("saved");
    let changed = prefabs.reload(&ModelImport::path_for(&model_path()));
    prefab::sync_sources(&mut world, &registry(), &mut prefabs, &changed);

    assert_eq!(drawn_and_collider_only(&world), (12, 0));
    assert_eq!(world.query::<Collider3D>().count(), 0);
    // The same records, renamed: a node's id is its path, not its name.
    assert_eq!(
        part(&world, "Floor-colonly"),
        named(&world, "Floor-colonly")
    );
}

mod siblings;
