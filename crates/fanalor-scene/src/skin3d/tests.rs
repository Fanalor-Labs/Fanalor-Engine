//! A skin's palette from its joint entities: bent as the CPU reference
//! says, a missing joint held with the mesh, too many refused, and the
//! component through a scene file.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Mat4, Quat, Vec3};
use fanalor_render::render3d::{
    deform, JointPalette3D, MeshData3D, SkinRefused, SkinVertex3D, Vertex3D, MAX_JOINTS,
};

use super::{joint_palette, skin_root, Skin3D};
use crate::hierarchy::{resolve_parents, set_parent, world_matrix_3d};
use crate::keyframes::target::resolve;
use crate::{ComponentRegistry, Name, SceneId, Transform3D};

/// A leg 0.4 m wide and 2 m tall standing on the origin, cut every half
/// metre: the hip holds it below 0.5 m, the knee from 1.5 m, both share
/// it at 1 m — the testkit walker's leg.
pub(crate) fn leg() -> MeshData3D {
    let shares = [(0.0, 0.0), (0.5, 0.0), (1.0, 0.5), (1.5, 1.0), (2.0, 1.0)];
    let mut vertices = Vec::new();
    let mut skin = Vec::new();
    for (y, knee) in shares {
        for x in [-0.2, 0.2] {
            vertices.push(Vertex3D {
                position: [x, y, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            });
            skin.push(SkinVertex3D::new(
                [0, 1, 0, 0],
                [1.0 - knee, knee, 0.0, 0.0],
            ));
        }
    }
    let mut indices = Vec::new();
    for i in 0..4u32 {
        let (a, b, c, d) = (2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 3);
        indices.extend([a, b, c, c, b, d]);
    }
    MeshData3D {
        vertices,
        indices,
        skin,
    }
}

/// The knee's inverse bind: it was bound a metre up.
pub(crate) fn knee_bind() -> [f32; 16] {
    Mat4::from_translation(Vec3::new(0.0, -1.0, 0.0)).to_cols_array()
}

fn named(world: &mut World, name: &str, parent: Option<Entity>, at: Transform3D) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Name::new(name));
    world.insert(e, at);
    if let Some(parent) = parent {
        set_parent(world, e, parent).expect("a plain reparent");
    }
    e
}

/// A rig at `at`: `Rig` holding `Hip` (holding `Knee` a metre up, turned
/// `bend` about +Z) and `Leg`, the skinned mesh's entity, whose skin
/// names `joints` from one up. Returns the rig, the leg.
pub(crate) fn rig(world: &mut World, at: Vec3, bend: f32, joints: &[&str]) -> (Entity, Entity) {
    let rig = named(world, "Rig", None, Transform3D::from_translation(at));
    let hip = named(world, "Hip", Some(rig), Transform3D::default());
    named(
        world,
        "Knee",
        Some(hip),
        Transform3D {
            translation: Vec3::Y,
            rotation: Quat::from_rotation_z(bend),
            ..Transform3D::default()
        },
    );
    // The mesh's own placement is taken out: wherever it sits, the joints
    // carry the vertices.
    let leg = named(
        world,
        "Leg",
        Some(rig),
        Transform3D::from_translation(Vec3::new(5.0, 0.0, 0.0)),
    );
    world.insert(
        leg,
        Skin3D {
            root: 1,
            joints: joints.iter().map(|j| (*j).to_owned()).collect(),
            inverse_binds: vec![Mat4::IDENTITY.to_cols_array(), knee_bind()],
        },
    );
    resolve_parents(world);
    (rig, leg)
}

/// `leg`'s palette as the draw list makes it, and the paths it missed.
fn palette_of(world: &World, leg: Entity) -> (Result<JointPalette3D, SkinRefused>, Vec<String>) {
    let skin = world.get::<Skin3D>(leg).expect("skinned");
    let mut missed = Vec::new();
    let palette = joint_palette(
        skin_root(world, leg, skin),
        skin,
        world_matrix_3d(world, leg),
        &mut |root, path| resolve(world, root, path),
        &|joint| world_matrix_3d(world, joint),
        &mut |path| missed.push(path.to_owned()),
    );
    (palette, missed)
}

#[test]
fn a_two_joint_strip_bends_as_the_cpu_reference_says() {
    let mut world = World::new();
    let (_, leg) = rig(
        &mut world,
        Vec3::ZERO,
        std::f32::consts::FRAC_PI_2,
        &["Hip", "Hip/Knee"],
    );
    let (palette, missed) = palette_of(&world, leg);
    let palette = palette.expect("two joints");
    assert!(missed.is_empty());
    let mesh = leg_mesh_posed(&world, leg, &palette);
    // The foot (2 m up) turned a quarter about the knee: one left, one up.
    let foot = |x: f32| Vec3::new(-1.0, 1.0 + x, 0.0);
    for (i, expected) in [(8, foot(-0.2)), (9, foot(0.2))] {
        assert!(
            (mesh[i] - expected).length() < 1e-4,
            "vertex {i}: {} vs {expected}",
            mesh[i]
        );
    }
    // The hip's vertices stay; the knee's, shared half and half, go
    // halfway: (−0.2, 1) to the average of itself and where the knee
    // alone turns it, (0, 0.8).
    assert!((mesh[0] - Vec3::new(-0.2, 0.0, 0.0)).length() < 1e-4);
    assert!(
        (mesh[4] - Vec3::new(-0.1, 0.9, 0.0)).length() < 1e-4,
        "{}",
        mesh[4]
    );
}

/// The leg's vertices posed by `palette`, in the world.
fn leg_mesh_posed(world: &World, leg: Entity, palette: &JointPalette3D) -> Vec<Vec3> {
    let data = self::leg();
    let model = world_matrix_3d(world, leg);
    deform(&data.vertices, &data.skin, palette)
        .into_iter()
        .map(|p| model.transform_point3(p))
        .collect()
}

#[test]
fn a_missing_joint_holds_its_vertices_with_the_mesh() {
    let mut world = World::new();
    let (_, leg) = rig(&mut world, Vec3::ZERO, 1.0, &["Hip", "Hip/Shin"]);
    let (palette, missed) = palette_of(&world, leg);
    let palette = palette.expect("still drawn");
    assert_eq!(missed, ["Hip/Shin"]);
    assert_eq!(palette.matrix(1), Affine3A::IDENTITY);
    // The foot, held by the missing joint alone, stays where the mesh
    // puts it: the leg's entity is 5 m along +X.
    let mesh = leg_mesh_posed(&world, leg, &palette);
    assert!(
        (mesh[8] - Vec3::new(4.8, 2.0, 0.0)).length() < 1e-4,
        "{}",
        mesh[8]
    );

    // A root the hierarchy is not deep enough for misses every joint.
    world.get_mut::<Skin3D>(leg).expect("skinned").root = 9;
    let (_, missed) = palette_of(&world, leg);
    assert_eq!(missed.len(), 2);
}

#[test]
fn more_joints_than_a_palette_holds_are_refused() {
    let mut world = World::new();
    let joints: Vec<String> = (0..=MAX_JOINTS).map(|_| "Hip".to_owned()).collect();
    let joints: Vec<&str> = joints.iter().map(String::as_str).collect();
    let (_, leg) = rig(&mut world, Vec3::ZERO, 0.0, &joints);
    let (palette, _) = palette_of(&world, leg);
    let refused = palette.expect_err("257 joints");
    assert_eq!(refused, SkinRefused::TooManyJoints { joints: 257 });
    assert!(refused.to_string().contains("256"), "{refused}");
}

#[test]
fn a_skin_round_trips_through_a_scene_file() {
    let mut world = World::new();
    let (_, leg) = rig(&mut world, Vec3::ZERO, 0.0, &["Hip", "Hip/Knee"]);
    let registry = ComponentRegistry::with_defaults();
    let file = crate::format::to_scene_file(&world, &registry).expect("saves");
    let mut loaded = World::new();
    crate::format::from_scene_file(&file, &registry, &mut loaded).expect("loads");
    let id = world.get::<SceneId>(leg).copied().expect("an id");
    let (back, _) = loaded
        .query::<SceneId>()
        .find(|(_, other)| **other == id)
        .expect("the leg came back");
    assert_eq!(loaded.get::<Skin3D>(back), world.get::<Skin3D>(leg));
}

#[test]
fn binds_out_of_step_with_the_joints_pose_without_a_panic() {
    let mut world = World::new();
    let (_, leg) = rig(&mut world, Vec3::ZERO, 1.0, &["Hip", "Hip/Knee"]);
    // Fewer: the knee past them binds at the identity.
    world
        .get_mut::<Skin3D>(leg)
        .expect("skinned")
        .inverse_binds
        .clear();
    let (palette, _) = palette_of(&world, leg);
    let fewer = palette.expect("posed");
    assert_eq!(fewer.len(), 2);
    let rig = skin_root(&world, leg, world.get::<Skin3D>(leg).expect("skinned"));
    let knee = resolve(&world, rig.expect("a parent up"), "Hip/Knee").expect("the knee");
    let unbound = world_matrix_3d(&world, leg).inverse() * world_matrix_3d(&world, knee);
    assert!(fewer.matrix(1).abs_diff_eq(unbound, 1e-5));
    // More: the binds past the joints are unused.
    world.get_mut::<Skin3D>(leg).expect("skinned").inverse_binds =
        vec![Mat4::IDENTITY.to_cols_array(), knee_bind(), knee_bind()];
    let (palette, _) = palette_of(&world, leg);
    assert_eq!(palette.expect("posed").len(), 2);
}
