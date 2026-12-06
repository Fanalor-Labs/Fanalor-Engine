use fanalor_assets::BuiltinMesh;
use fanalor_core::egui;
use fanalor_render::glam::Affine3A;

use fanalor_scene::MeshInstance3D;

use super::super::bounds::no_bounds;
use super::*;

/// From 10 m back on +Z, looking at the origin, 90° high, square.
fn view() -> View3D {
    let eye = Affine3A::from_translation(Vec3::new(0.0, 0.0, 10.0));
    View3D::perspective(eye, std::f32::consts::FRAC_PI_2, 1.0, 0.1, None)
}

fn rect() -> Rect {
    Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 400.0))
}

fn spawn(world: &mut World, at: Vec3, mesh: Option<BuiltinMesh>) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform3D::from_translation(at));
    if let Some(mesh) = mesh {
        world.insert(e, MeshInstance3D::new(mesh));
    }
    e
}

#[test]
fn the_sub_frustum_holds_what_projects_inside_the_box_only() {
    let vp = view().view_projection();
    let frustum =
        sub_frustum(vp, Vec2::new(-0.5, -0.5), Vec2::new(0.0, 0.5)).expect("a box with area");
    let project = |p: Vec3| {
        let clip = vp * p.extend(1.0);
        clip.truncate().truncate() / clip.w
    };
    for (point, inside) in [
        (Vec3::new(-2.0, 0.0, 0.0), true),
        (Vec3::new(-2.0, 0.0, -30.0), true),
        (Vec3::new(1.0, 0.0, 0.0), false),
        (Vec3::new(-2.0, 6.0, 0.0), false),
        (Vec3::new(-2.0, 0.0, 20.0), false),
    ] {
        let ndc = project(point);
        let projects_inside =
            point.z < 10.0 && (-0.5..=0.0).contains(&ndc.x) && (-0.5..=0.5).contains(&ndc.y);
        assert_eq!(projects_inside, inside, "{point} at {ndc}");
        assert_eq!(frustum.contains(point), inside, "{point}");
    }
    // Within 1e-4 of the box's edge in NDC, both ways.
    let edge = |x: f32| {
        let p = Vec3::new(x * 10.0, 0.0, 0.0);
        frustum.contains(p)
    };
    assert!(edge(-0.5 + 1.0e-4) && !edge(-0.5 - 1.0e-4));
    assert!(sub_frustum(vp, Vec2::ZERO, Vec2::new(0.0, 1.0)).is_none());
}

#[test]
fn a_box_takes_in_what_lies_wholly_inside_furthest_first() {
    let mut world = World::new();
    // Each 1 m cube at 10 m from the eye covers 1/10 of the half
    // width: 20 points about its centre.
    let left = spawn(
        &mut world,
        Vec3::new(-4.0, 0.0, 0.0),
        Some(BuiltinMesh::Cube),
    );
    let far_left = spawn(
        &mut world,
        Vec3::new(-4.0, 0.0, -10.0),
        Some(BuiltinMesh::Cube),
    );
    let across = spawn(
        &mut world,
        Vec3::new(0.0, 0.0, 0.0),
        Some(BuiltinMesh::Cube),
    );
    let point = spawn(&mut world, Vec3::new(-3.0, 1.0, 0.0), None);
    let unsaved = world.spawn();
    world.insert(
        unsaved,
        Transform3D::from_translation(Vec3::new(-4.0, 0.0, 0.0)),
    );
    // Columns 0–200 (x ≤ 0 in NDC), rows 150–250 (y within ±0.25):
    // the cube at the origin is cut through, so left out.
    let area = Rect::from_min_max(Pos2::new(0.0, 150.0), Pos2::new(200.0, 250.0));
    let taken = within(&world, (&view(), rect()), area, &no_bounds);
    assert_eq!(taken, vec![far_left, left, point]);
    assert!(
        !taken.contains(&across),
        "a box through a mesh does not take it"
    );
    // A box with no area takes nothing.
    let line = Rect::from_min_max(Pos2::new(10.0, 10.0), Pos2::new(10.0, 300.0));
    assert!(within(&world, (&view(), rect()), line, &no_bounds).is_empty());
}

#[test]
fn an_orthographic_box_takes_in_by_screen_place_whatever_the_depth() {
    let mut world = World::new();
    // 10 m above and below the centre, square: 20 points a metre.
    let eye = Affine3A::from_translation(Vec3::new(0.0, 0.0, 10.0));
    let view = View3D::orthographic(eye, 10.0, 1.0, 0.1, 100.0);
    let cube = Some(BuiltinMesh::Cube);
    let near = spawn(&mut world, Vec3::new(-4.0, 0.0, 0.0), cube);
    // At the box's left edge 40 m out: inside, as it would not be in
    // perspective, where depth shrinks it toward the centre.
    let edge = spawn(&mut world, Vec3::new(-9.4, 0.0, -30.0), cube);
    let far = spawn(&mut world, Vec3::new(-4.0, 0.0, -50.0), cube);
    let point = spawn(&mut world, Vec3::new(-3.0, 1.0, -20.0), None);
    // Past the far plane (105.5 m): not wholly inside.
    let beyond = spawn(&mut world, Vec3::new(-4.0, 0.0, -95.0), cube);
    let across = spawn(&mut world, Vec3::ZERO, cube);
    // Columns 0–200 (x from −10 to 0), rows 150–250 (y within ±2.5).
    let area = Rect::from_min_max(Pos2::new(0.0, 150.0), Pos2::new(200.0, 250.0));
    let taken = within(&world, (&view, rect()), area, &no_bounds);
    assert_eq!(taken, vec![far, edge, point, near], "furthest first");
    assert!(!taken.contains(&beyond) && !taken.contains(&across));
}
