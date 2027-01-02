//! Skinned meshes in the draw list: drawn alone with their palettes,
//! culled by their posed joints, a broken skin warned once and drawn
//! unbent.

use fanalor_assets::{AssetPath, MeshPath, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Vec3};
use fanalor_render::render3d::{deform, View3D, MAX_JOINTS};

use super::DrawList3D;
use crate::hierarchy::world_matrix_3d;
use crate::skin3d::tests::{leg, rig};
use crate::{MeshInstance3D, Skin3D};

/// At the origin looking down −Z, 90° high, square.
pub(super) fn view() -> View3D {
    View3D::perspective(
        Affine3A::IDENTITY,
        std::f32::consts::FRAC_PI_2,
        1.0,
        0.1,
        None,
    )
}

/// A store holding the leg as `models/leg.glb#Mesh0/Primitive0`.
pub(super) fn meshes() -> (Meshes, MeshPath) {
    let mut meshes = Meshes::new();
    let path = AssetPath::new("models/leg.glb#Mesh0/Primitive0").expect("a path");
    meshes.insert_file(&path, leg()).expect("drawable");
    (meshes, MeshPath::File(path))
}

fn draw_leg(world: &mut World, mesh: &MeshPath, at: Vec3, joints: &[&str]) -> Entity {
    let (_, leg) = rig(world, at, std::f32::consts::FRAC_PI_2, joints);
    world.insert(leg, MeshInstance3D::new(mesh.clone()));
    leg
}

#[test]
fn skinned_instances_of_one_mesh_are_never_drawn_together() {
    let mut world = World::new();
    let (mut meshes, mesh) = meshes();
    draw_leg(
        &mut world,
        &mesh,
        Vec3::new(-1.0, -1.0, -6.0),
        &["Hip", "Hip/Knee"],
    );
    draw_leg(
        &mut world,
        &mesh,
        Vec3::new(1.0, -1.0, -6.0),
        &["Hip", "Hip/Knee"],
    );
    // Two of the same mesh with no skin are still one draw.
    for x in [-1.0, 1.0] {
        let e = world.spawn();
        world.insert(e, crate::SceneId::new());
        world.insert(
            e,
            crate::Transform3D::from_translation(Vec3::new(x, 0.0, -9.0)),
        );
        world.insert(e, MeshInstance3D::new(mesh.clone()));
    }
    let list = DrawList3D::from_world(&world, &view(), &mut meshes, None, None);
    let skinned: Vec<_> = list.draws.iter().filter(|d| d.skin.is_some()).collect();
    let rigid: Vec<_> = list.draws.iter().filter(|d| d.skin.is_none()).collect();
    assert_eq!(skinned.len(), 2, "{:?}", list.draws);
    assert!(skinned.iter().all(|d| d.instances.len() == 1));
    assert_ne!(skinned[0].skin, skinned[1].skin);
    assert_eq!(rigid.len(), 1);
    assert_eq!(rigid[0].instances.len(), 2);
    assert_eq!(list.skins.len(), 2);
    // Each palette padded to the joints the mesh names.
    assert!(list.skins.iter().all(|p| p.len() == 2));
}

#[test]
fn a_skinned_mesh_is_culled_by_its_posed_joints_and_bounded_by_them() {
    let mut world = World::new();
    let (mut meshes, mesh) = meshes();
    // The rig is in front of the eye; the leg's own entity is 5 m to its
    // right — out of view, and where an unposed box would cull it.
    let leg_entity = draw_leg(
        &mut world,
        &mesh,
        Vec3::new(-1.0, -1.0, -3.0),
        &["Hip", "Hip/Knee"],
    );
    let list = DrawList3D::from_world(&world, &view(), &mut meshes, None, None);
    assert_eq!(list.instances.len(), 1, "drawn where its joints are");
    world.remove::<Skin3D>(leg_entity);
    let unposed = DrawList3D::from_world(&world, &view(), &mut meshes, None, None);
    assert_eq!(unposed.instances.len(), 0, "its own box is out of view");
    let palette = &list.skins[0];
    let data = leg();
    let model = world_matrix_3d(&world, leg_entity);
    let bounds = list.reach[0].bounds;
    for p in deform(&data.vertices, &data.skin, palette) {
        let p = model.transform_point3(p);
        assert!(
            (bounds.min - Vec3::splat(1e-4)).cmple(p).all()
                && p.cmple(bounds.max + Vec3::splat(1e-4)).all(),
            "{p} is outside {bounds:?}"
        );
    }
}

#[test]
fn a_missing_joint_is_warned_once_and_too_many_draw_unbent() {
    let mut world = World::new();
    let (mut meshes, mesh) = meshes();
    let missing = draw_leg(
        &mut world,
        &mesh,
        Vec3::new(0.0, -1.0, -6.0),
        &["Hip", "Nope"],
    );
    let mut list = DrawList3D::from_world(&world, &view(), &mut meshes, None, None);
    list.rebuild(&world, &view(), &mut meshes, None, None);
    let said: usize = list
        .own
        .warned
        .skins
        .missing
        .values()
        .map(|s| s.len())
        .sum();
    assert_eq!(said, 1, "said once");
    assert_eq!(list.draws.len(), 1);

    let many: Vec<String> = (0..=MAX_JOINTS).map(|_| "Hip".to_owned()).collect();
    world.get_mut::<Skin3D>(missing).expect("skinned").joints = many;
    list.rebuild(&world, &view(), &mut meshes, None, None);
    assert_eq!(list.draws.len(), 1, "still drawn");
    assert_eq!(list.draws[0].skin, None, "unbent");
    assert!(list.skins.is_empty());
}
