//! Stage 174: a model's nodes named for collision, headless. A ball lands
//! on a `Floor-colonly` (its triangles) and on a `UBX_` box's top (a box
//! fitted to its mesh's bounds); neither node is drawn.

use fanalor_assets::{BuiltinMesh, Meshes, ModelColliders};
use fanalor_core::{App, Headless};
use fanalor_ecs::Entity;
use fanalor_render::glam::{Affine3A, Vec3};
use fanalor_render::render3d::View3D;
use fanalor_scene::{Collider3D, DrawList3D, MeshInstance3D, RigidBody3D, SceneId, Transform3D};
use fanalor_testkit::gltf::{primitive, GltfBuilder};
use fanalor_testkit::scratch_root;

use crate::alone;
use crate::models::{place_model, FRAME};

/// How far apart along x the two landings are.
const APART: f32 = 30.0;

/// A model of three nodes, each the built-in cube's triangles stretched:
/// `Floor-colonly`, 20 × 1 × 20 m, its top at y = 0 at the origin; a
/// `UBX_Block` of 4 × 2 × 4 m, its top at y = 0, `APART` m along x; and a
/// plain `Marker` drawn 10 m behind them.
fn named_gltf() -> String {
    let cube = BuiltinMesh::Cube.generate();
    let indices: Vec<u16> = cube.indices.iter().map(|&i| i as u16).collect();
    let mut builder = GltfBuilder::new();
    let add = |builder: &mut GltfBuilder, name: &str, size: [f32; 3], at: [f32; 3]| {
        let points: Vec<[f32; 3]> = cube
            .vertices
            .iter()
            .map(|v| {
                let [x, y, z] = v.position;
                [x * size[0], (y - 0.5) * size[1], z * size[2]]
            })
            .collect();
        let positions = builder.add_positions(&points);
        let indices = builder.add_indices(&indices);
        let mesh = builder.add_mesh(
            name,
            &[primitive(&[("POSITION", positions)], Some(indices), None)],
        );
        let [x, y, z] = at;
        builder.add_node_json(format!(
            r#"{{"name":"{name}","mesh":{mesh},"translation":[{x},{y},{z}]}}"#
        ));
    };
    add(&mut builder, "Floor-colonly", [20.0, 1.0, 20.0], [0.0; 3]);
    add(
        &mut builder,
        "UBX_Block",
        [4.0, 2.0, 4.0],
        [APART, 0.0, 0.0],
    );
    add(&mut builder, "Marker", [1.0; 3], [APART / 2.0, 1.0, -10.0]);
    builder.to_gltf()
}

/// A dynamic ball of radius 0.5 m, its centre 2 m up at `x`.
fn drop_ball(app: &mut App, x: f32) -> Entity {
    let ball = app.world.spawn();
    app.world.insert(ball, SceneId::new());
    app.world
        .insert(ball, Transform3D::from_translation(Vec3::new(x, 2.0, 0.0)));
    app.world.insert(ball, Collider3D::sphere(0.5));
    app.world.insert(ball, RigidBody3D::new_dynamic(1.0));
    ball
}

#[test]
fn acceptance_2_balls_rest_on_a_colonly_floor_and_a_ubx_box_headless() {
    let _alone = alone();
    fanalor_core::logging::init(false);
    let root = scratch_root();
    let mut app = App::default().with_asset_root(root.path());
    app.gravity_3d = Vec3::new(0.0, -9.81, 0.0);
    place_model(
        &mut app,
        root.path(),
        "models/named.gltf",
        &named_gltf(),
        ModelColliders::None,
        Transform3D::default(),
    );
    let balls = [drop_ball(&mut app, 0.0), drop_ball(&mut app, APART)];
    let mut session = Headless::new(app);
    session.take_logs();

    session.step(120, FRAME);

    for (ball, on) in balls.iter().zip(["Floor-colonly", "UBX_Block"]) {
        let y = session
            .world()
            .get::<Transform3D>(*ball)
            .expect("a transform")
            .translation
            .y;
        assert!((y - 0.5).abs() < 0.02, "the ball on {on} rests at y = {y}");
    }
    let refused = session
        .take_logs()
        .into_iter()
        .filter(|line| line.message.contains("does not collide"))
        .count();
    assert_eq!(refused, 0, "\"does not collide\" lines");

    // Drawn: the marker alone, never a node named for collision only.
    let world = session.world();
    let collider_only: Vec<Entity> = world
        .query::<Collider3D>()
        .filter(|(entity, _)| {
            world.get::<MeshInstance3D>(*entity).is_none() && !balls.contains(entity)
        })
        .map(|(entity, _)| entity)
        .collect();
    assert_eq!(collider_only.len(), 2, "the floor and the block");
    let view = View3D::perspective(
        Affine3A::from_translation(Vec3::new(APART / 2.0, 5.0, 60.0)),
        std::f32::consts::FRAC_PI_2,
        16.0 / 9.0,
        0.1,
        None,
    );
    let list = DrawList3D::from_world(world, &view, &mut Meshes::new(), None, None);
    let drawn_collider_only = list
        .entities
        .iter()
        .filter(|entity| collider_only.contains(entity))
        .count();
    assert_eq!(drawn_collider_only, 0, "collider-only nodes drawn");
    assert_eq!(list.entities.len(), 1, "the marker is drawn");
}
