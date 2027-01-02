//! The draw list over decals: which are laid and in what order, what takes
//! which, and what is left out.

use std::collections::HashMap;

use fanalor_assets::{AssetPath, BuiltinMesh, Handle, Meshes, TextureSizes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Quat, UVec2, Vec3};
use fanalor_render::render3d::{DecalShows3D, View3D, MAX_DECALS, MAX_DECAL_SETS};
use fanalor_render::Texture;

use super::{CrowdedDecals3D, DrawList3D, Merged3D, SpriteImages3D, Stores3D};
use crate::{decal3d, Decal3D, MeshInstance3D, SceneId, Sprite3D, SpriteAlpha3D, Transform3D};

struct Images(HashMap<AssetPath, Handle<Texture>>);

impl TextureSizes for Images {
    fn size(&self, _: Handle<Texture>) -> Option<UVec2> {
        Some(UVec2::splat(64))
    }

    fn placeholder(&self) -> Handle<Texture> {
        Handle::forge(0, 0)
    }
}

impl SpriteImages3D for Images {
    fn find(&self, path: &AssetPath) -> Option<Handle<Texture>> {
        self.0.get(path).copied()
    }
}

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a path")
}

/// At the origin looking down −Z, 90° high, square.
fn view() -> View3D {
    let wide = std::f32::consts::FRAC_PI_2;
    View3D::perspective(Affine3A::IDENTITY, wide, 1.0, 0.1, None)
}

fn insert<T: 'static>(world: &mut World, at: Vec3, component: T) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform3D::from_translation(at));
    world.insert(e, component);
    e
}

fn cube(world: &mut World, at: Vec3, light_layers: u32) -> Entity {
    let mesh = MeshInstance3D {
        light_layers,
        ..MeshInstance3D::new(BuiltinMesh::Cube)
    };
    insert(world, at, mesh)
}

fn list_of(world: &World, merged: &[Merged3D<'_>], view: &View3D, images: &Images) -> DrawList3D {
    let mut list = DrawList3D::default();
    let mut meshes = Meshes::new();
    let stores = Stores3D {
        images: Some(images),
        target: Some(Handle::forge(9, 0)),
        ..Stores3D::new(&mut meshes, None)
    };
    list.rebuild_merged(world, merged, view, stores, None);
    list
}

fn list(world: &World) -> DrawList3D {
    list_of(world, &[], &view(), &Images(HashMap::new()))
}

/// The decals `entity`'s instance takes, by where they are laid.
fn on(list: &DrawList3D, entity: Entity) -> Vec<u32> {
    let at = list.entities.iter().position(|e| *e == entity);
    let set = list.instances[at.expect("drawn")].decals();
    let mask = match set {
        0 => 0,
        set => list.decals.sets.masks()[usize::from(set) - 1],
    };
    (0..64).filter(|bit| mask >> bit & 1 == 1).collect()
}

const AHEAD: Vec3 = Vec3::new(0.0, 0.0, -5.0);

#[test]
fn a_mesh_takes_what_reaches_it_on_its_layers() {
    let mut world = World::new();
    let near = cube(&mut world, AHEAD, 1);
    let far = cube(&mut world, Vec3::new(3.0, 0.0, -5.0), 1);
    let other = cube(&mut world, AHEAD, 0b10);
    insert(&mut world, AHEAD, Decal3D::disc(1.0));
    let second = Decal3D {
        layers: 0b10,
        order: 1,
        ..Decal3D::disc(3.0)
    };
    insert(&mut world, AHEAD, second);
    // Behind the eye, of no size and of no opacity: not laid.
    insert(&mut world, -AHEAD, Decal3D::disc(1.0));
    insert(&mut world, AHEAD, Decal3D::disc(0.0));
    let clear = Decal3D {
        opacity: 0.0,
        ..Decal3D::disc(1.0)
    };
    insert(&mut world, AHEAD, clear);
    let list = list(&world);
    assert_eq!(list.decals.decals.len(), 2);
    assert_eq!(on(&list, near), [0]);
    assert!(on(&list, far).is_empty());
    assert_eq!(on(&list, other), [0, 1]);
    assert_eq!(list.decals.crowded, CrowdedDecals3D::default());
}

#[test]
fn a_box_s_corner_is_not_its_bounds() {
    // A long thin box aslant: its bounds hold the cube, the box does not.
    let mut world = World::new();
    let beside = cube(&mut world, Vec3::new(2.0, -2.0, -8.0), 1);
    let under = cube(&mut world, Vec3::new(2.0, 2.0, -8.0), 1);
    let decal = Decal3D {
        size: Vec3::new(8.0, 0.5, 0.5),
        ..Decal3D::default()
    };
    let e = insert(&mut world, Vec3::new(0.0, 0.0, -8.0), decal);
    let aslant = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
    let placed = Transform3D::from_translation(Vec3::new(0.0, 0.0, -8.0));
    world.insert(e, placed.with_rotation(aslant));
    let list = list(&world);
    assert_eq!(on(&list, under), [0]);
    assert!(on(&list, beside).is_empty());
}

#[test]
fn seventeen_on_a_mesh_leave_off_the_farthest_from_the_eye() {
    let mut world = World::new();
    let floor = cube(&mut world, AHEAD, 1);
    // The farthest first, so an order of arrival would drop the last.
    let farthest = insert(&mut world, AHEAD - Vec3::Z * 0.4, Decal3D::disc(0.5));
    for i in 0..16 {
        let at = AHEAD + Vec3::X * (i as f32 - 8.0) * 0.01;
        insert(&mut world, at, Decal3D::disc(0.5));
    }
    let crowded = list(&world);
    assert_eq!(crowded.decals.decals.len(), 17, "the view has them all");
    // The first laid is the first entity: the one left off.
    assert_eq!(on(&crowded, floor), (1..17).collect::<Vec<_>>());
    let said = crowded.decals.crowded;
    assert_eq!((said.meshes, said.most, said.dropped), (1, 17, 0));
    world.despawn(farthest);
    let fits = list(&world);
    assert_eq!(on(&fits, floor).len(), 16);
    assert_eq!(fits.decals.crowded, CrowdedDecals3D::default());
}

#[test]
fn a_view_keeps_the_sixty_four_most_in_its_eye() {
    let mut world = World::new();
    cube(&mut world, AHEAD, 1);
    for i in 0..66 {
        let at = Vec3::new(0.0, 0.0, -3.0 - i as f32);
        insert(&mut world, at, Decal3D::disc(0.5));
    }
    // At a side of the view, no farther than those kept.
    let aside = Decal3D {
        color: [0.5, 0.0, 0.0],
        ..Decal3D::disc(0.5)
    };
    insert(&mut world, Vec3::new(45.0, 0.0, -46.0), aside);
    let has_it = |list: &DrawList3D| list.decals.decals.iter().any(|d| d.color[0] == 0.5);
    let first = list(&world);
    assert_eq!(first.decals.decals.len(), MAX_DECALS);
    assert_eq!(first.decals.crowded.dropped, 3);
    assert!(!has_it(&first));
    // Seen orthographically, how far from the middle alone counts: looked
    // at, it is the first.
    let over = Affine3A::from_translation(Vec3::new(45.0, 0.0, 0.0));
    let flat = View3D::orthographic(over, 60.0, 1.0, 0.1, 200.0);
    let flat = list_of(&world, &[], &flat, &Images(HashMap::new()));
    assert_eq!(flat.decals.decals.len(), MAX_DECALS);
    assert!(has_it(&flat));
}

/// A ring ahead of an order of its own, and a crowd of prints at the feet:
/// the prints make room for it, on the mesh and in the view.
#[test]
fn a_higher_order_is_not_pushed_out_by_what_is_nearer() {
    let mut world = World::new();
    let floor = cube(&mut world, AHEAD, 1);
    let ahead = |order| Decal3D {
        order,
        color: [0.5, 0.0, 0.0],
        ..Decal3D::disc(0.5)
    };
    let ring = insert(&mut world, AHEAD - Vec3::Z * 0.4, ahead(1));
    for i in 0..MAX_DECALS + 3 {
        let at = AHEAD + Vec3::new(i as f32 * 0.005, 0.0, 0.3);
        insert(&mut world, at, Decal3D::disc(0.5));
    }
    // Where the ring is among those laid, and how many the floor takes.
    let on_floor = |list: &DrawList3D| {
        let laid = list.decals.decals.iter().position(|d| d.color[0] == 0.5);
        let taken = on(list, floor);
        let has_it = laid.is_some_and(|at| taken.contains(&(at as u32)));
        (laid, has_it, taken.len())
    };
    let crowded = list(&world);
    let last = MAX_DECALS - 1;
    assert_eq!(on_floor(&crowded), (Some(last), true, 16));
    let said = crowded.decals.crowded;
    assert_eq!((said.dropped, said.most), (4, MAX_DECALS));
    // Of their order, it is the farthest; of a lower one, all the more.
    for order in [0, -1] {
        world.insert(ring, ahead(order));
        assert_eq!(on_floor(&list(&world)), (None, false, 16));
    }
}

/// Laid by their order, then the later left, whatever their distance: a
/// camera that moves never swaps two.
#[test]
fn they_are_laid_by_order_then_by_when_they_were_left() {
    let mut world = World::new();
    cube(&mut world, AHEAD, 1);
    // Told apart by their red.
    let red = |red: f32, order| Decal3D {
        order,
        color: [red, 0.0, 0.0],
        ..Decal3D::default()
    };
    let at = Transform3D::from_translation(AHEAD);
    decal3d::leave(&mut world, red(0.1, 0), at, 10);
    decal3d::leave(&mut world, red(0.2, 0), at, 10);
    insert(&mut world, AHEAD, red(0.3, 2));
    insert(&mut world, AHEAD, red(0.4, 0));
    insert(&mut world, AHEAD, red(0.5, -1));
    let reds =
        |list: &DrawList3D| -> Vec<f32> { list.decals.decals.iter().map(|d| d.color[0]).collect() };
    let wanted = [0.5, 0.4, 0.1, 0.2, 0.3];
    assert_eq!(reds(&list(&world)), wanted);
    let aside = Affine3A::from_translation(Vec3::new(1.0, 0.0, 2.0));
    let moved = View3D::perspective(aside, 1.0, 1.0, 0.1, None);
    let moved = list_of(&world, &[], &moved, &Images(HashMap::new()));
    assert_eq!(reds(&moved), wanted);
}

#[test]
fn sprites_and_what_blends_take_none() {
    let mut world = World::new();
    let images = Images(HashMap::from([(path("pane.png"), Handle::forge(1, 0))]));
    for alpha in [SpriteAlpha3D::Mask(0.5), SpriteAlpha3D::Blend] {
        let sprite = Sprite3D {
            alpha,
            ..Sprite3D::new(path("pane.png"))
        };
        insert(&mut world, AHEAD, sprite);
    }
    insert(&mut world, AHEAD, Decal3D::disc(2.0));
    let list = list_of(&world, &[], &view(), &images);
    assert_eq!(list.instances.len(), 2);
    assert!(list.instances.iter().all(|i| i.decals() == 0));
}

#[test]
fn a_picture_waits_for_its_image_and_is_named_once() {
    let mut world = World::new();
    cube(&mut world, AHEAD, 1);
    for name in ["a.png", "b.png", "a.png", "late.png", "own.png"] {
        insert(&mut world, AHEAD, Decal3D::picture(path(name), Vec3::ONE));
    }
    let images = Images(HashMap::from([
        (path("a.png"), Handle::forge(1, 0)),
        (path("b.png"), Handle::forge(2, 0)),
        // What the camera draws into.
        (path("own.png"), Handle::forge(9, 0)),
    ]));
    let list = list_of(&world, &[], &view(), &images);
    let shows: Vec<DecalShows3D> = list.decals.decals.iter().map(|d| d.shows).collect();
    assert_eq!(shows, [0, 1, 0].map(DecalShows3D::Picture));
    let pictures = [Handle::forge(1, 0), Handle::forge(2, 0)];
    assert_eq!(list.decals.pictures, pictures);
}

/// A merged world's decals fall where its world stands, tinted as it, and
/// on what is drawn beside it as well.
#[test]
fn a_merged_world_s_are_moved_and_tinted_with_it() {
    let (mut world, mut other) = (World::new(), World::new());
    let here = cube(&mut world, AHEAD, 1);
    insert(&mut other, Vec3::ZERO, Decal3D::disc(1.0));
    let merged = Merged3D::new(&other, 7)
        .with_placement(Affine3A::from_translation(AHEAD))
        .with_tint([0.5, 0.25, 1.0, 0.5]);
    let images = Images(HashMap::new());
    let list = list_of(&world, &[merged], &view(), &images);
    assert_eq!(on(&list, here), [0]);
    let decal = &list.decals.decals[0];
    assert_eq!((decal.color, decal.opacity), ([0.5, 0.25, 1.0], 0.5));
}

#[test]
fn a_broken_decal_is_left_out_and_the_rest_are_laid() {
    let mut world = World::new();
    let mesh = cube(&mut world, AHEAD, 1);
    insert(&mut world, Vec3::splat(f32::NAN), Decal3D::disc(1.0));
    let broken = Decal3D {
        size: Vec3::new(1.0, f32::INFINITY, 1.0),
        ..Decal3D::default()
    };
    insert(&mut world, AHEAD, broken);
    let faint = Decal3D {
        opacity: f32::NAN,
        ..Decal3D::default()
    };
    insert(&mut world, AHEAD, faint);
    insert(&mut world, AHEAD, Decal3D::disc(1.0));
    let list = list(&world);
    assert_eq!(list.decals.decals.len(), 1);
    assert_eq!(on(&list, mesh), [0]);
}

/// More combinations than a frame holds: what does not fit takes one of
/// those there, less than its own, and never a decal that does not reach.
#[test]
fn past_the_sets_there_is_room_for_a_mesh_takes_fewer() {
    let mut world = World::new();
    // A layer each: a mesh's layers are its combination.
    for bit in 0..11 {
        let decal = Decal3D {
            layers: 1 << bit,
            order: bit,
            ..Decal3D::disc(2.0)
        };
        insert(&mut world, AHEAD, decal);
    }
    let meshes: Vec<(Entity, u32)> = (1..2048)
        .map(|layers| (cube(&mut world, AHEAD, layers), layers))
        .collect();
    let list = list(&world);
    assert_eq!(list.decals.sets.masks().len(), MAX_DECAL_SETS);
    let mut whole = 0;
    for (at, entity) in list.entities.iter().enumerate() {
        let layers = meshes.iter().find(|(e, _)| e == entity).expect("one").1;
        let set = usize::from(list.instances[at].decals());
        let mask = if set == 0 {
            0
        } else {
            list.decals.sets.masks()[set - 1]
        };
        assert_eq!(mask & !u64::from(layers), 0, "only what reaches it");
        whole += usize::from(mask == u64::from(layers));
    }
    assert!(whole >= MAX_DECAL_SETS, "{whole}");
}
