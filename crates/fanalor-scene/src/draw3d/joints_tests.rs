//! Skins' joints kept from rebuild to rebuild (#250): after each change
//! that moves what a path names — a joint renamed, reparented, despawned
//! and its slot reused, a sibling of the same name come first, the skin
//! edited, its root despawned, another world drawn by the same list, a
//! merged world sharing the list's indices — a list kept from the last
//! rebuild poses what a list made afresh does.

use fanalor_assets::{MeshPath, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Mat4, Quat, Vec3};

use super::skins_tests::{meshes, view};
use super::{DrawList3D, Merged3D, Stores3D};
use crate::hierarchy::{resolve_parents, set_parent};
use crate::skin3d::tests::knee_bind;
use crate::{MeshInstance3D, Name, SceneId, Skin3D, Transform3D};

/// The entities of a [`rig`].
struct Rig {
    rig: Entity,
    hip: Entity,
    knee: Entity,
    leg: Entity,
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

/// Turned `angle` about +Z, `up` metres up.
fn bent(up: f32, angle: f32) -> Transform3D {
    Transform3D {
        translation: Vec3::Y * up,
        rotation: Quat::from_rotation_z(angle),
        ..Transform3D::default()
    }
}

/// `Rig` in front of the eye holding `Hip` (holding `Knee`) and `Leg`,
/// the skinned mesh, whose skin names `Hip` and `Hip/Knee` from one up.
/// Every joint is bent its own way, so a joint swapped for another moves
/// the palette.
fn rig(world: &mut World, mesh: &MeshPath) -> Rig {
    let rig = named(
        world,
        "Rig",
        None,
        Transform3D::from_translation(Vec3::new(0.0, -1.0, -6.0)),
    );
    let leg = leg(world, mesh, rig);
    let hip = named(world, "Hip", Some(rig), bent(0.0, 0.3));
    let knee = named(world, "Knee", Some(hip), bent(1.0, 0.5));
    resolve_parents(world);
    Rig {
        rig,
        hip,
        knee,
        leg,
    }
}

/// The skinned leg under `parent`.
fn leg(world: &mut World, mesh: &MeshPath, parent: Entity) -> Entity {
    let leg = named(world, "Leg", Some(parent), Transform3D::default());
    world.insert(leg, MeshInstance3D::new(mesh.clone()));
    world.insert(
        leg,
        Skin3D {
            root: 1,
            joints: vec!["Hip".to_owned(), "Hip/Knee".to_owned()],
            inverse_binds: vec![Mat4::IDENTITY.to_cols_array(), knee_bind()],
        },
    );
    leg
}

/// Rebuilds `list` for `world` and checks it against a list made afresh;
/// its palettes, to compare the next change's with.
fn posed(list: &mut DrawList3D, world: &World, meshes: &mut Meshes) -> Vec<String> {
    list.rebuild(world, &view(), meshes, None, None);
    let fresh = DrawList3D::from_world(world, &view(), meshes, None, None);
    assert_eq!(list.skins, fresh.skins, "posed as found afresh");
    assert_eq!(list.draws, fresh.draws);
    list.skins.iter().map(|p| format!("{p:?}")).collect()
}

/// A list that has posed `world` once, its joints kept.
fn kept(world: &World, meshes: &mut Meshes) -> (DrawList3D, Vec<String>) {
    let mut list = DrawList3D::default();
    let before = posed(&mut list, world, meshes);
    assert_eq!(list.skins.len(), 1);
    assert_eq!(posed(&mut list, world, meshes), before, "nothing changed");
    (list, before)
}

#[test]
fn a_joint_renamed_is_found_again() {
    let mut world = World::new();
    let (mut meshes, mesh) = meshes();
    let r = rig(&mut world, &mesh);
    let (mut list, before) = kept(&world, &mut meshes);
    world.insert(r.knee, Name::new("Shin"));
    assert_ne!(posed(&mut list, &world, &mut meshes), before, "held");
    world.insert(r.knee, Name::new("Knee"));
    assert_eq!(posed(&mut list, &world, &mut meshes), before, "named again");
}

#[test]
fn a_joint_reparented_is_found_again() {
    let mut world = World::new();
    let (mut meshes, mesh) = meshes();
    let r = rig(&mut world, &mesh);
    let (mut list, before) = kept(&world, &mut meshes);
    set_parent(&mut world, r.knee, r.rig).expect("a plain reparent");
    assert_ne!(
        posed(&mut list, &world, &mut meshes),
        before,
        "not Hip/Knee"
    );
    set_parent(&mut world, r.knee, r.hip).expect("a plain reparent");
    assert_eq!(posed(&mut list, &world, &mut meshes), before);
}

#[test]
fn a_joint_despawned_and_its_slot_reused_is_found_again() {
    let mut world = World::new();
    let (mut meshes, mesh) = meshes();
    let r = rig(&mut world, &mesh);
    let (mut list, before) = kept(&world, &mut meshes);
    world.despawn(r.knee);
    assert_ne!(posed(&mut list, &world, &mut meshes), before, "held");
    let knee = named(&mut world, "Knee", Some(r.hip), bent(1.0, -0.8));
    assert_eq!(knee.index(), r.knee.index(), "the slot reused");
    assert_ne!(knee, r.knee, "under a new generation");
    let after = posed(&mut list, &world, &mut meshes);
    assert_ne!(after, before, "bent the new knee's way");
}

#[test]
fn a_sibling_of_the_same_name_that_comes_first_is_found() {
    let mut world = World::new();
    let (mut meshes, mesh) = meshes();
    // A slot ahead of the rig's, freed once the joints are kept: the next
    // spawn takes it, ahead of the knee in the hierarchy's order.
    let early = world.spawn();
    let r = rig(&mut world, &mesh);
    let (mut list, before) = kept(&world, &mut meshes);
    world.despawn(early);
    assert_eq!(posed(&mut list, &world, &mut meshes), before);
    let twin = named(&mut world, "Knee", Some(r.hip), bent(1.0, -0.8));
    assert!(twin.index() < r.knee.index());
    assert_ne!(posed(&mut list, &world, &mut meshes), before, "the twin");
}

#[test]
fn a_skin_edited_is_found_again() {
    let mut world = World::new();
    let (mut meshes, mesh) = meshes();
    let r = rig(&mut world, &mesh);
    let (mut list, before) = kept(&world, &mut meshes);
    let skin = world.get_mut::<Skin3D>(r.leg).expect("skinned");
    skin.joints.reverse();
    let swapped = posed(&mut list, &world, &mut meshes);
    assert_ne!(swapped, before);
    let skin = world.get_mut::<Skin3D>(r.leg).expect("skinned");
    skin.joints.reverse();
    skin.root = 0;
    assert_ne!(
        posed(&mut list, &world, &mut meshes),
        before,
        "from the leg"
    );
    world.get_mut::<Skin3D>(r.leg).expect("skinned").root = 1;
    assert_eq!(posed(&mut list, &world, &mut meshes), before);
}

#[test]
fn a_root_with_no_parent_despawned_holds_every_joint() {
    let mut world = World::new();
    let (mut meshes, mesh) = meshes();
    let r = rig(&mut world, &mesh);
    let (mut list, before) = kept(&world, &mut meshes);
    assert!(world.get::<crate::hierarchy::Parent>(r.rig).is_none());
    world.despawn(r.rig);
    // The leg and the hip keep their links, to a dead entity.
    assert_ne!(posed(&mut list, &world, &mut meshes), before);
}

#[test]
fn another_world_with_the_same_entities_is_found_in_afresh() {
    let (mut meshes, mesh) = meshes();
    let mut first = World::new();
    rig(&mut first, &mesh);
    let (mut list, before) = kept(&first, &mut meshes);
    // The same handles, a hot reload's or a scene's rebuilt world: the
    // rig and the leg where they were, the first knee's slot a stray
    // under the rig, and the hip's knee one further.
    let mut second = World::new();
    let rig_entity = named(
        &mut second,
        "Rig",
        None,
        Transform3D::from_translation(Vec3::new(0.0, -1.0, -6.0)),
    );
    let leg_entity = leg(&mut second, &mesh, rig_entity);
    let hip = named(&mut second, "Hip", Some(rig_entity), bent(0.0, 0.3));
    named(&mut second, "Stray", Some(rig_entity), bent(1.0, -0.8));
    named(&mut second, "Knee", Some(hip), bent(1.0, 0.9));
    resolve_parents(&mut second);
    assert!(first.is_alive(leg_entity) && second.is_alive(leg_entity));
    assert_ne!(posed(&mut list, &second, &mut meshes), before);
    assert_eq!(posed(&mut list, &first, &mut meshes), before, "and back");
}

#[test]
fn a_merged_world_sharing_the_lists_indices_keeps_its_own_joints() {
    let (mut meshes, mesh) = meshes();
    let mut own = World::new();
    rig(&mut own, &mesh);
    let mut other = World::new();
    let r = rig(&mut other, &mesh);
    other.insert(r.knee, Name::new("Shin"));
    let merged = [Merged3D::new(&other, 7)];
    let mut list = DrawList3D::default();
    for _ in 0..2 {
        list.rebuild_merged(
            &own,
            &merged,
            &view(),
            Stores3D::new(&mut meshes, None),
            None,
        );
        let fresh = {
            let mut fresh = DrawList3D::default();
            fresh.rebuild_merged(
                &own,
                &merged,
                &view(),
                Stores3D::new(&mut meshes, None),
                None,
            );
            fresh
        };
        assert_eq!(list.skins.len(), 2);
        assert_ne!(list.skins[0], list.skins[1], "the shin is not found");
        assert_eq!(list.skins, fresh.skins);
    }
}
