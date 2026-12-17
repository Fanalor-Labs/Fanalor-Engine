//! The 3D snaps against built-in meshes whose answers are known: a cube
//! dropped on a plane and a 30° ramp, three dropped as one undo entry, a
//! cube set on a wall plain and aligned, a corner landed on a corner.

use fanalor_assets::{BuiltinMesh, MeshPath, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::camera3d::Ray3D;
use fanalor_scene::format::ComponentRegistry;
use fanalor_scene::{hierarchy, MeshInstance3D, SceneId, Transform3D};

use super::floor::{drop_to_floor, Floored};
use super::*;
use crate::euler_hint::EulerHints;
use crate::gizmo::held3d::Held3D;
use crate::gizmo::screen3d::tests::looking;
use crate::gizmo::screen3d::Screen3D;
use crate::selection::Selection;
use crate::undo::{History, SceneView, UndoContext, UndoHost};

/// No snap key held.
const NONE: held::SnapKeys = held::SnapKeys {
    vertex: false,
    surface: false,
};
/// V held.
const VERTEX: held::SnapKeys = held::SnapKeys {
    vertex: true,
    surface: false,
};
/// Ctrl+Shift held.
const SURFACE: held::SnapKeys = held::SnapKeys {
    vertex: false,
    surface: true,
};

/// A mesh instance of `mesh` placed by `transform`.
fn spawn(world: &mut World, mesh: BuiltinMesh, transform: Transform3D) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, transform);
    world.insert(e, MeshInstance3D::new(MeshPath::Builtin(mesh)));
    e
}

/// A 1 m cube centred at `at`.
fn cube(world: &mut World, at: Vec3) -> Entity {
    spawn(world, BuiltinMesh::Cube, Transform3D::from_translation(at))
}

/// `builtin:plane` 20 m across turned `degrees` about Z, through `at`.
fn plane(world: &mut World, degrees: f32, at: Vec3) -> Entity {
    let transform = Transform3D::from_translation(at)
        .with_rotation(Quat::from_rotation_z(degrees.to_radians()))
        .with_scale(Vec3::splat(20.0));
    spawn(world, BuiltinMesh::Plane, transform)
}

/// The world corners of `entity`'s cube.
fn corners_of(world: &World, entity: Entity) -> Vec<Vec3> {
    group_corners(
        world,
        Some(&Meshes::new()),
        &[(entity, hierarchy::world_matrix_3d(world, entity))],
    )
}

#[test]
fn a_cube_dropped_lands_on_a_plane_and_on_a_ramp_by_its_lowest_corner() {
    let meshes = Meshes::new();
    let mut world = World::new();
    plane(&mut world, 0.0, Vec3::ZERO);
    let a = cube(&mut world, Vec3::new(0.0, 5.0, 0.0));
    let floored = drop_to_floor(&mut world, &meshes, &[a]);
    assert_eq!(floored.moved.len(), 1);
    assert_eq!(floored.said(), None);
    let bottom = corners_of(&world, a)
        .iter()
        .map(|c| c.y)
        .fold(f32::MAX, f32::min);
    assert!(bottom.abs() <= 1.0e-4, "bottom at {bottom}");

    let mut world = World::new();
    plane(&mut world, 30.0, Vec3::ZERO);
    let a = cube(&mut world, Vec3::new(1.0, 5.0, 0.0));
    drop_to_floor(&mut world, &meshes, &[a]);
    let ramp = |c: Vec3| c.y - c.x * 30f32.to_radians().tan();
    let gaps: Vec<f32> = corners_of(&world, a).into_iter().map(ramp).collect();
    let lowest = gaps.iter().copied().fold(f32::MAX, f32::min);
    assert!(
        lowest.abs() <= 1.0e-3,
        "its lowest corner {lowest} m off the ramp"
    );
    assert!(
        gaps.iter().all(|&g| g >= -1.0e-3),
        "a corner below: {gaps:?}"
    );
}

#[test]
fn with_nothing_below_nothing_moves_and_one_line_says_so() {
    let meshes = Meshes::new();
    let mut world = World::new();
    plane(&mut world, 0.0, Vec3::ZERO);
    let off = cube(&mut world, Vec3::new(40.0, 5.0, 0.0));
    let before = *world.get::<Transform3D>(off).expect("placed");
    let floored = drop_to_floor(&mut world, &meshes, &[off]);
    assert_eq!(floored.nothing_below, vec![off]);
    assert_eq!(world.get::<Transform3D>(off), Some(&before), "unchanged");
    let said = floored.said().expect("said");
    assert_eq!(said.lines().count(), 1, "{said}");
    // Three with nothing below them: still one line.
    let three = Floored {
        moved: Vec::new(),
        nothing_below: vec![off; 3],
        unwritten: Vec::new(),
    };
    assert_eq!(three.said().map(|s| s.lines().count()), Some(1));

    // Over the floor but under a parent scaled to nothing: it cannot be
    // moved, and the line says that rather than "nothing below".
    let parent = world.spawn();
    world.insert(parent, SceneId::new());
    world.insert(
        parent,
        Transform3D::from_translation(Vec3::new(0.0, 5.0, 0.0)).with_scale(Vec3::ZERO),
    );
    let flat = cube(&mut world, Vec3::ZERO);
    hierarchy::set_parent(&mut world, flat, parent).expect("no cycle");
    let floored = drop_to_floor(&mut world, &meshes, &[flat]);
    assert_eq!(floored.unwritten, vec![flat], "{floored:?}");
    assert!(floored.nothing_below.is_empty(), "{floored:?}");
    let said = floored.said().expect("said");
    assert!(said.contains("could not be moved"), "{said}");
    assert!(!said.contains("nothing is drawn below"), "{said}");
}

/// An [`UndoHost`] with no `App` and no GPU behind it.
struct Host(World);

impl UndoHost for Host {
    fn world(&mut self) -> &mut World {
        &mut self.0
    }
    fn reset_physics(&mut self) {}
    fn resolve_scene_assets(&mut self) {}
}

#[test]
fn three_selected_drop_as_one_undo_entry_that_puts_all_three_back() {
    let meshes = Meshes::new();
    let registry = ComponentRegistry::with_defaults();
    let mut host = Host(World::new());
    plane(&mut host.0, 0.0, Vec3::ZERO);
    let three: Vec<Entity> = [-2.0, 0.0, 2.0]
        .map(|x| cube(&mut host.0, Vec3::new(x, 3.0 + x, 0.0)))
        .to_vec();
    let before: Vec<(SceneId, Transform3D)> = three
        .iter()
        .map(|&e| {
            let id = *host.0.get::<SceneId>(e).expect("an id");
            (id, *host.0.get::<Transform3D>(e).expect("placed"))
        })
        .collect();
    let mut selection = Selection::default();
    for &e in &three {
        selection.add(e);
    }
    let ids = selection.ids(&host.0);
    fn view<'a>(
        world: &'a World,
        registry: &'a ComponentRegistry,
        ids: &[SceneId],
    ) -> SceneView<'a> {
        SceneView {
            world,
            registry,
            selected: ids.to_vec(),
        }
    }
    let mut history = History::default();
    history.watch(view(&host.0, &registry, &ids), ids.iter().copied());
    history.begin(
        floor::LABEL,
        view(&host.0, &registry, &ids),
        ids.iter().copied(),
    );
    let tops = selection.tops(&host.0);
    let floored = drop_to_floor(&mut host.0, &meshes, &tops);
    history.commit(view(&host.0, &registry, &ids));
    history.end_frame(view(&host.0, &registry, &ids));
    assert_eq!(floored.moved.len(), 3);
    assert_eq!(history.len(), 1, "one entry for three");
    assert_eq!(history.undo_label(), Some(floor::LABEL));
    for &e in &three {
        let y = host.0.get::<Transform3D>(e).expect("placed").translation.y;
        assert!((y - 0.5).abs() <= 1.0e-4, "{y}");
    }
    let mut gizmo = crate::gizmo::Gizmo::default();
    let ctx = UndoContext {
        registry: &registry,
        selected: &mut selection,
        gizmo: &mut gizmo,
    };
    assert!(history.undo(ctx, &mut host));
    for (id, was) in before {
        let now = fanalor_scene::format::entity_with_id(&host.0, id)
            .and_then(|e| host.0.get::<Transform3D>(e).copied());
        assert_eq!(now, Some(was), "put back");
    }
}

/// A move held on `entity` alone, as the bridge holds one, through a view
/// from `eye` at the origin.
fn held_alone(world: &World, entity: Entity, eye: Vec3) -> (Screen3D, Held3D) {
    let screen = looking(eye, Vec3::ZERO);
    let mut selection = Selection::default();
    selection.add(entity);
    let origin = hierarchy::world_transform_3d(world, entity).translation;
    let press = screen.project(origin).expect("on screen");
    let mut hints = EulerHints::default();
    let held = held::hold(world, &selection, &screen, None, press, &mut hints).expect("held");
    (screen, held)
}

#[test]
fn a_cube_dragged_over_a_wall_sits_on_it_and_aligned_stands_up_along_its_normal() {
    let meshes = Meshes::new();
    for align in [false, true] {
        let mut world = World::new();
        // A wall at x = 3 facing −X: the plane's up turned 90° about Z.
        plane(&mut world, 90.0, Vec3::new(3.0, 0.0, 0.0));
        let a = cube(&mut world, Vec3::ZERO);
        let (screen, mut holding) = held_alone(&world, a, Vec3::new(-6.0, 2.0, 4.0));
        let grid = crate::snap::Snap {
            align,
            ..Default::default()
        };
        let snap = SnapTo3D {
            grid: &grid,
            meshes: Some(&meshes),
        };
        let ray = Ray3D {
            origin: Vec3::new(-2.0, 1.0, 0.3),
            direction: Vec3::X,
        };
        let pointer = (Vec2::ZERO, &ray);
        let change = held::change(&holding, &world, &snap, &screen, pointer, SURFACE)
            .expect("the wall under the ray");
        let mut hints = EulerHints::default();
        assert!(holding.apply(&mut world, change, &mut hints));
        let at = hierarchy::world_transform_3d(&world, a);
        // The face toward the wall is on it; aligned, that face is its
        // bottom and its up is the wall's normal.
        let nearest = corners_of(&world, a)
            .iter()
            .map(|c| c.x)
            .fold(f32::MIN, f32::max);
        assert!((nearest - 3.0).abs() <= 1.0e-3, "its face at x = {nearest}");
        assert!(at.translation.distance(Vec3::new(2.5, 1.0, 0.3)) <= 1.0e-3);
        let up = at.rotation * Vec3::Y;
        if align {
            assert!(up.angle_between(Vec3::NEG_X) <= 1.0e-3, "up {up}");
            let bottom = at.translation - up * 0.5;
            assert!((bottom.x - 3.0).abs() <= 1.0e-3, "its bottom on the wall");
        } else {
            assert!(up.distance(Vec3::Y) <= 1.0e-6, "unturned: {up}");
        }
        // Without Ctrl+Shift, or over nothing, the surface does not snap.
        assert!(held::change(&holding, &world, &snap, &screen, pointer, NONE).is_none());
        let away = Ray3D {
            direction: Vec3::NEG_X,
            ..ray
        };
        let nothing = (Vec2::ZERO, &away);
        assert!(held::change(&holding, &world, &snap, &screen, nothing, SURFACE).is_none());
    }
}

#[test]
fn a_v_drag_lands_one_cube_s_corner_on_another_s() {
    let meshes = Meshes::new();
    let mut world = World::new();
    let a = cube(&mut world, Vec3::ZERO);
    cube(&mut world, Vec3::new(3.0, 0.2, -1.0));
    let screen = looking(Vec3::new(1.5, 3.0, 6.0), Vec3::new(1.5, 0.0, 0.0));
    let mut selection = Selection::default();
    selection.add(a);
    let grid = crate::snap::Snap::default();
    let snap = SnapTo3D {
        grid: &grid,
        meshes: Some(&meshes),
    };
    let a_corner = Vec3::splat(0.5);
    let b_corner = Vec3::new(2.5, 0.7, -0.5);
    let near = |p: Vec3| screen.project(p).expect("on screen") + Vec2::new(4.0, -3.0);
    let mut hints = EulerHints::default();
    // A press far from the selection's vertices is no V drag.
    let far = screen.project(Vec3::new(1.5, 0.0, 0.0)).expect("on screen");
    assert!(held::grab_vertex(&world, &selection, &snap, &screen, far, &mut hints).is_none());
    let mut holding = held::grab_vertex(
        &world,
        &selection,
        &snap,
        &screen,
        near(a_corner),
        &mut hints,
    )
    .expect("a corner of the selection under the press");
    assert_eq!(holding.anchor, Some(a_corner));
    // Off every vertex, it does not snap: the view plane moves it.
    let empty = near(Vec3::new(1.5, -1.0, 0.0));
    let ray = screen.ray(empty).expect("a ray");
    assert!(held::change(&holding, &world, &snap, &screen, (empty, &ray), VERTEX).is_none());
    let to = near(b_corner);
    let ray = screen.ray(to).expect("a ray");
    // V let go: the anchor rides the view's plane, no vertex snap.
    assert!(held::change(&holding, &world, &snap, &screen, (to, &ray), NONE).is_none());
    let change =
        held::change(&holding, &world, &snap, &screen, (to, &ray), VERTEX).expect("B's corner");
    assert!(holding.apply(&mut world, change, &mut hints));
    let moved = hierarchy::world_transform_3d(&world, a).translation + a_corner;
    assert!(moved.distance(b_corner) <= 1.0e-5, "A's corner at {moved}");
}

#[test]
fn what_is_drawn_leaves_the_group_out_and_a_mesh_not_loaded_is_its_magenta_cube() {
    let meshes = Meshes::new();
    let mut world = World::new();
    let parent = cube(&mut world, Vec3::ZERO);
    let child = cube(&mut world, Vec3::new(0.0, 2.0, 0.0));
    hierarchy::set_parent(&mut world, child, parent).expect("no cycle");
    let other = cube(&mut world, Vec3::X * 5.0);
    let file = MeshPath::parse("models/gone.glb#Mesh0/Primitive0").expect("a path");
    world.insert(other, MeshInstance3D::new(file));
    let outside = drawn(&world, &meshes, Among::Outside(&[parent]));
    let entities: Vec<Entity> = outside.iter().map(|d| d.entity).collect();
    assert_eq!(entities, vec![other]);
    let cube_bounds = meshes.bounds_of(&MeshPath::Builtin(BuiltinMesh::Cube));
    assert_eq!(
        Some(outside[0].placed.bounds),
        cube_bounds,
        "drawn as the cube"
    );
    let inside = drawn(&world, &meshes, Among::Inside(&[parent]));
    assert_eq!(inside.len(), 2, "the parent and what hangs under it");
    // The group's corners: both cubes', the child where it hangs.
    let corners = corners_of(&world, parent);
    assert_eq!(corners.len(), 16);
    let top = corners.iter().map(|c| c.y).fold(f32::MIN, f32::max);
    assert!((top - 2.5).abs() < 1.0e-6);
}

#[test]
fn set_on_a_ramp_from_an_orthographic_eye_it_rests_there_and_end_leaves_it() {
    // An orthographic view's eye is kilometres back: the point the
    // surface snap sets the cube on is the ramp's own, not a fraction of
    // a millimetre into it, so End finds it resting and moves it nowhere.
    let meshes = Meshes::new();
    let tan = 30f32.to_radians().tan();
    for (x, z) in [
        (1.0, 0.5),
        (-2.3, 1.7),
        (3.1, -2.9),
        (0.4, 4.2),
        (-4.4, -0.8),
    ] {
        let mut world = World::new();
        plane(&mut world, 30.0, Vec3::ZERO);
        let a = cube(&mut world, Vec3::new(0.0, 6.0, 0.0));
        let (screen, mut holding) = held_alone(&world, a, Vec3::new(-6.0, 9.0, 8.0));
        let grid = crate::snap::Snap::default();
        let snap = SnapTo3D {
            grid: &grid,
            meshes: Some(&meshes),
        };
        let direction = Vec3::new(0.2, -1.0, 0.1).normalize();
        let ray = Ray3D {
            origin: Vec3::new(x, x * tan, z) - direction * 5000.0,
            direction,
        };
        let change = held::change(
            &holding,
            &world,
            &snap,
            &screen,
            (Vec2::ZERO, &ray),
            SURFACE,
        )
        .expect("the ramp under the ray");
        let mut hints = EulerHints::default();
        assert!(holding.apply(&mut world, change, &mut hints));
        let set = hierarchy::world_transform_3d(&world, a).translation;
        let floored = drop_to_floor(&mut world, &meshes, &[a]);
        assert_eq!(floored.nothing_below, Vec::<Entity>::new(), "sunk into it");
        let fall = floored.moved.first().map_or(f32::NAN, |&(_, fall)| fall);
        assert!(fall <= 1.0e-4, "End dropped it {fall} m more");
        let left = hierarchy::world_transform_3d(&world, a).translation;
        assert!(left.distance(set) <= 1.0e-4, "{set} to {left}");
    }
}

#[test]
fn a_child_turned_under_a_parent_scaled_unevenly_is_boxed_and_dropped_as_drawn() {
    // Scaled (2, 0.1, 1) and the child turned 30° about Z under it: the
    // child's world matrix is sheared, which no translation, rotation and
    // scale holds. What is boxed — for a drag and for End — is where it is
    // drawn.
    let meshes = Meshes::new();
    let mut world = World::new();
    plane(&mut world, 0.0, Vec3::ZERO);
    let parent = world.spawn();
    world.insert(parent, SceneId::new());
    world.insert(
        parent,
        Transform3D::from_translation(Vec3::new(0.0, 5.0, 0.0))
            .with_scale(Vec3::new(2.0, 0.1, 1.0)),
    );
    let child = spawn(
        &mut world,
        BuiltinMesh::Cube,
        Transform3D::from_translation(Vec3::ZERO)
            .with_rotation(Quat::from_rotation_z(30f32.to_radians())),
    );
    hierarchy::set_parent(&mut world, child, parent).expect("no cycle");
    let cube_bounds = meshes
        .bounds_of(&MeshPath::Builtin(BuiltinMesh::Cube))
        .expect("the cube's box");
    let drawn = |world: &World| {
        let model = hierarchy::world_matrix_3d(world, child);
        box_corners(&cube_bounds).map(|c| model.transform_point3(c))
    };
    let (_, holding) = held_alone(&world, child, Vec3::new(0.0, 8.0, 12.0));
    let held = group_corners(&world, Some(&meshes), &holding.starts());
    for (got, want) in held.iter().zip(drawn(&world)) {
        assert!(
            got.distance(want) <= 1.0e-5,
            "{got} boxed where {want} is drawn"
        );
    }
    let floored = drop_to_floor(&mut world, &meshes, &[child]);
    assert_eq!(floored.moved.len(), 1, "{floored:?}");
    let lowest = drawn(&world).iter().map(|c| c.y).fold(f32::MAX, f32::min);
    assert!(
        lowest.abs() <= 1.0e-4,
        "its lowest drawn corner at {lowest}"
    );
}
