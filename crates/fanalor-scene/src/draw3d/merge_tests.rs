//! Worlds merged into a draw list (stage 181): drawn among its own,
//! tinted, marked, and warned about apart.

use fanalor_assets::{BuiltinMesh, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Vec3};
use fanalor_render::render3d::View3D;

use super::{DrawList3D, Merged3D, Stores3D};
use crate::{MeshInstance3D, SceneId, Sprite3D, Transform3D};

/// At the origin looking down −Z, 90° high, square.
fn view() -> View3D {
    View3D::perspective(
        Affine3A::IDENTITY,
        std::f32::consts::FRAC_PI_2,
        1.0,
        0.1,
        None,
    )
}

fn cube(world: &mut World, at: Vec3, color: [f32; 4]) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform3D::from_translation(at));
    world.insert(
        e,
        MeshInstance3D {
            color,
            ..MeshInstance3D::new(BuiltinMesh::Cube)
        },
    );
    e
}

fn rebuild(list: &mut DrawList3D, world: &World, merged: &[Merged3D<'_>], meshes: &mut Meshes) {
    list.rebuild_merged(world, merged, &view(), Stores3D::new(meshes, None), None);
}

#[test]
fn a_merged_world_is_drawn_among_the_lists_own_tinted_and_marked() {
    let mut meshes = Meshes::new();
    let mut own = World::new();
    let near = cube(&mut own, Vec3::new(0.0, 0.0, -3.0), [1.0; 4]);
    let mut side = World::new();
    let far = cube(&mut side, Vec3::new(0.0, 0.0, -6.0), [0.8, 0.6, 0.4, 1.0]);
    let mut list = DrawList3D::default();
    let half = [0.5, 0.5, 0.5, 1.0];
    rebuild(
        &mut list,
        &own,
        &[Merged3D::new(&side, 7).with_tint(half)],
        &mut meshes,
    );
    assert_eq!(list.instances.len(), 2);
    assert_eq!(list.draws.len(), 1, "one mesh, one material: one draw");
    assert_eq!(
        list.entities,
        vec![near, far],
        "front to back, across worlds"
    );
    assert_eq!(list.merged, vec![false, true]);
    assert_eq!(list.instances[0].tint, [1.0; 4]);
    assert_eq!(
        list.instances[1].tint,
        [0.4, 0.3, 0.2, 1.0],
        "its colour, halved"
    );
    assert_eq!(list.merged.len(), list.instances.len());

    // Merged again with nothing: the list is its world's alone.
    rebuild(&mut list, &own, &[], &mut meshes);
    assert_eq!(list.entities, vec![near]);
    assert_eq!(list.merged, vec![false]);
    assert!(
        list.merged_worlds.contains_key(&7),
        "merging nothing keeps what was said of a merged world"
    );
}

#[test]
fn a_merged_world_is_drawn_when_the_lists_own_draws_nothing() {
    let mut meshes = Meshes::new();
    let own = World::new();
    let mut side = World::new();
    cube(&mut side, Vec3::new(0.0, 0.0, -3.0), [1.0; 4]);
    let mut list = DrawList3D::default();
    rebuild(&mut list, &own, &[Merged3D::new(&side, 7)], &mut meshes);
    assert_eq!(list.merged, vec![true]);
}

#[test]
fn each_worlds_broken_entities_are_said_apart() {
    let mut meshes = Meshes::new();
    let mut own = World::new();
    let fine = cube(&mut own, Vec3::new(0.0, 0.0, -3.0), [1.0; 4]);
    let mut side = World::new();
    let broken = cube(&mut side, Vec3::new(0.0, 0.0, -3.0), [1.0; 4]);
    side.insert(broken, Transform3D::from_translation(Vec3::splat(f32::NAN)));
    assert_eq!(fine, broken, "one index in each world");
    let mut list = DrawList3D::default();
    let merged = [Merged3D::new(&side, 7)];
    rebuild(&mut list, &own, &merged, &mut meshes);
    assert!(list.merged_worlds[&7].warned.meshes.contains(&broken));
    assert!(
        list.own.warned.meshes.is_empty(),
        "the list's own entity of that index is fine"
    );
    assert_eq!(list.merged, vec![false]);

    // The list's own breaking later is said, though the side's was.
    own.insert(fine, Transform3D::from_translation(Vec3::splat(f32::NAN)));
    rebuild(&mut list, &own, &merged, &mut meshes);
    assert!(list.own.warned.meshes.contains(&fine));
}

#[test]
fn a_merged_worlds_warnings_outlive_rebuilds_that_merge_nothing() {
    let mut meshes = Meshes::new();
    let own = World::new();
    let mut side = World::new();
    let broken = cube(&mut side, Vec3::new(0.0, 0.0, -3.0), [1.0; 4]);
    side.insert(broken, Transform3D::from_translation(Vec3::splat(f32::NAN)));
    let mut list = DrawList3D::default();
    let merged = [Merged3D::new(&side, 3)];
    rebuild(&mut list, &own, &merged, &mut meshes);
    // A camera's shot between two of the view's: merges nothing.
    rebuild(&mut list, &own, &[], &mut meshes);
    assert!(
        list.merged_worlds[&3].warned.meshes.contains(&broken),
        "kept"
    );
    // Another merged world after: the first's are let go, the second's kept.
    let mut other = World::new();
    cube(&mut other, Vec3::new(0.0, 0.0, -3.0), [1.0; 4]);
    rebuild(&mut list, &own, &[Merged3D::new(&other, 4)], &mut meshes);
    assert!(!list.merged_worlds.contains_key(&3));
    assert!(list.merged_worlds.contains_key(&4));
}

#[test]
fn a_merged_world_stands_at_its_placement() {
    let mut meshes = Meshes::new();
    let own = World::new();
    let mut side = World::new();
    let placed = cube(&mut side, Vec3::new(1.0, 0.0, 0.0), [1.0; 4]);
    // One with no transform of its own stands at the placement itself.
    let bare = side.spawn();
    side.insert(bare, MeshInstance3D::new(BuiltinMesh::Cube));
    let mut list = DrawList3D::default();
    let placement = Affine3A::from_rotation_translation(
        fanalor_render::glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Vec3::new(0.0, 0.0, -5.0),
    );
    rebuild(
        &mut list,
        &own,
        &[Merged3D::new(&side, 1).with_placement(placement)],
        &mut meshes,
    );
    let at = |entity: Entity| {
        let i = list
            .entities
            .iter()
            .position(|e| *e == entity)
            .expect("drawn");
        let m = list.instances[i].model;
        Vec3::new(m[0][3], m[1][3], m[2][3])
    };
    // (1, 0, 0) turned a quarter about +Y is (0, 0, −1), then moved.
    assert!(
        (at(placed) - Vec3::new(0.0, 0.0, -6.0)).length() < 1e-5,
        "{}",
        at(placed)
    );
    assert!(
        (at(bare) - Vec3::new(0.0, 0.0, -5.0)).length() < 1e-5,
        "{}",
        at(bare)
    );
    let bounds = list.gathered_bounds().expect("two cubes");
    assert!(
        (bounds.center() - Vec3::new(0.0, 0.0, -5.5)).length() < 1e-5,
        "{bounds:?}"
    );
}

#[test]
fn sprites_of_two_worlds_share_their_surfaces_slots() {
    let mut meshes = Meshes::new();
    let sprite = |world: &mut World, at: Vec3, double_sided: bool| {
        let e = world.spawn();
        world.insert(e, Transform3D::from_translation(at));
        world.insert(
            e,
            Sprite3D {
                double_sided,
                ..Sprite3D::default()
            },
        );
    };
    let mut own = World::new();
    sprite(&mut own, Vec3::new(0.0, 0.0, -3.0), false);
    let mut side = World::new();
    sprite(&mut side, Vec3::new(0.5, 0.0, -4.0), false);
    sprite(&mut side, Vec3::new(-0.5, 0.0, -4.0), true);
    let mut list = DrawList3D::default();
    rebuild(&mut list, &own, &[Merged3D::new(&side, 7)], &mut meshes);
    assert_eq!(list.instances.len(), 3);
    let surfaces: std::collections::HashSet<_> = list.draws.iter().map(|d| d.material).collect();
    assert_eq!(
        surfaces.len(),
        2,
        "one surface each, whichever world: {:?}",
        list.draws
    );
}

#[test]
fn the_gathered_bounds_hold_what_the_view_left_out() {
    let mut meshes = Meshes::new();
    let mut own = World::new();
    cube(&mut own, Vec3::new(0.0, 0.0, -3.0), [1.0; 4]);
    let mut side = World::new();
    // Behind the eye: culled, but gathered.
    cube(&mut side, Vec3::new(0.0, 0.0, 10.0), [1.0; 4]);
    let mut list = DrawList3D::default();
    assert_eq!(list.gathered_bounds(), None, "nothing gathered yet");
    rebuild(&mut list, &own, &[Merged3D::new(&side, 7)], &mut meshes);
    assert_eq!(list.instances.len(), 1);
    let bounds = list.gathered_bounds().expect("two cubes");
    assert!(
        (bounds.min - Vec3::new(-0.5, -0.5, -3.5)).length() < 1e-5,
        "{bounds:?}"
    );
    assert!(
        (bounds.max - Vec3::new(0.5, 0.5, 10.5)).length() < 1e-5,
        "{bounds:?}"
    );
}
