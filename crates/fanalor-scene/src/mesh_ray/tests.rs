//! The mesh ray, the box sweep and the nearest vertex against shapes whose
//! answers are known: `builtin:cube`'s face planes, a UV sphere's radius,
//! a plane and a 30° ramp under a dropped cube.

use std::f32::consts::{PI, TAU};

use fanalor_assets::BuiltinMesh;
use fanalor_render::glam::{Affine3A, Quat, Vec2, Vec3};
use fanalor_render::render3d::{Aabb3, MeshData3D, Vertex3D};
use fanalor_testkit::synth::Noise;

use super::*;

fn placed(mesh: &MeshData3D, model: Affine3A) -> PlacedMesh3D<'_> {
    PlacedMesh3D {
        mesh,
        bounds: mesh.bounds().expect("vertices"),
        model,
    }
}

/// A uniform number in [lo, hi).
fn uniform(noise: &mut Noise, lo: f32, hi: f32) -> f32 {
    lo + (hi - lo) * (noise.next_sample() as f32 * 0.5 + 0.5)
}

/// A direction uniform over the sphere.
fn direction(noise: &mut Noise) -> Vec3 {
    let z = uniform(noise, -1.0, 1.0);
    let angle = uniform(noise, 0.0, TAU);
    let r = (1.0 - z * z).max(0.0).sqrt();
    Vec3::new(r * angle.cos(), r * angle.sin(), z)
}

/// A ray from 3 to 6 m out, in any direction, aimed at a point within
/// `aim` of the origin on every axis.
fn seeded_ray(noise: &mut Noise, aim: f32) -> Ray3D {
    let origin = direction(noise) * uniform(noise, 3.0, 6.0);
    let target = Vec3::new(
        uniform(noise, -aim, aim),
        uniform(noise, -aim, aim),
        uniform(noise, -aim, aim),
    );
    Ray3D {
        origin,
        direction: (target - origin).normalize(),
    }
}

#[test]
fn ten_thousand_rays_meet_the_cube_on_its_face_planes() {
    let cube = BuiltinMesh::Cube.generate();
    let at = placed(&cube, Affine3A::IDENTITY);
    let mut noise = Noise::new(180);
    let (mut worst_plane, mut worst_normal) = (0.0f32, 0.0f32);
    for _ in 0..10_000 {
        let ray = seeded_ray(&mut noise, 0.49);
        let hit = super::ray(&at, &ray, 100.0).expect("aimed inside the cube");
        // The face met: the axis the point is furthest along.
        let p = hit.point;
        let axis = p.abs().max_position();
        let plane = (p[axis].abs() - 0.5).abs();
        let mut face = Vec3::ZERO;
        face[axis] = p[axis].signum();
        worst_plane = worst_plane.max(plane);
        worst_normal = worst_normal.max(hit.normal.distance(face));
        assert!(hit.normal.dot(ray.direction) < 0.0, "faces the ray");
    }
    assert!(worst_plane <= 1.0e-5, "a hit {worst_plane} m off its face");
    assert!(
        worst_normal <= 1.0e-5,
        "a normal {worst_normal} off its face's"
    );
}

/// A UV sphere of `radius`, `segments` around and `rings` from pole to
/// pole, its vertices on the analytic sphere.
fn uv_sphere(radius: f32, segments: u32, rings: u32) -> MeshData3D {
    let mut mesh = MeshData3D::default();
    for i in 0..=rings {
        let (sin_v, cos_v) = (i as f32 / rings as f32 * PI).sin_cos();
        for j in 0..=segments {
            let (sin_u, cos_u) = (j as f32 / segments as f32 * TAU).sin_cos();
            let n = Vec3::new(sin_v * sin_u, cos_v, sin_v * cos_u);
            mesh.vertices.push(Vertex3D {
                position: (n * radius).to_array(),
                normal: n.to_array(),
                uv: [0.0, 0.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
            });
        }
    }
    let columns = segments + 1;
    for i in 0..rings {
        for j in 0..segments {
            let a = i * columns + j;
            let (b, c, d) = (a + columns, a + columns + 1, a + 1);
            mesh.indices.extend([a, b, c, a, c, d]);
        }
    }
    mesh
}

#[test]
fn ten_thousand_rays_meet_a_uv_sphere_within_its_flat_facets_sagitta() {
    let sphere = uv_sphere(1.0, 64, 32);
    let at = placed(&sphere, Affine3A::IDENTITY);
    let mut noise = Noise::new(64);
    // A facet spans π/32 a side, its corners on the sphere and its middle
    // sunk most: from the middle to a corner is √2 · π/64, so the deepest
    // a facet sinks is 1 − cos(√2 · π/64), the sagitta across its
    // diagonal. The spec's 1 − cos(π/64) is the sagitta along one side
    // only — about half as deep — which a ray into a facet's middle
    // passes: most of the 10 000 do.
    let diagonal = 1.0 - (std::f32::consts::SQRT_2 * PI / 64.0).cos();
    let mut worst = 0.0f32;
    for _ in 0..10_000 {
        let ray = seeded_ray(&mut noise, 0.5);
        let hit = super::ray(&at, &ray, 100.0).expect("aimed inside the sphere");
        let off = 1.0 - hit.point.length();
        assert!(off >= -1.0e-5, "outside the sphere by {}", -off);
        worst = worst.max(off);
        // The facet's normal leans from the radius by at most the facet's
        // half-diagonal angle.
        let lean = hit.normal.angle_between(hit.point.normalize());
        assert!(
            lean <= std::f32::consts::SQRT_2 * PI / 64.0 + 1.0e-4,
            "{lean}"
        );
    }
    assert!(
        worst <= diagonal + 1.0e-6,
        "{worst} m inside, past {diagonal}"
    );
}

#[test]
fn a_placed_mesh_is_met_through_its_model_matrix_and_its_normals_through_the_inverse_transpose() {
    let cube = BuiltinMesh::Cube.generate();
    // Stretched to 4 × 1 × 1, turned 30° about Y, moved to (10, 0, 0).
    let turn = Quat::from_rotation_y(30f32.to_radians());
    let model = Affine3A::from_scale_rotation_translation(
        Vec3::new(4.0, 1.0, 1.0),
        turn,
        Vec3::new(10.0, 0.0, 0.0),
    );
    let at = placed(&cube, model);
    // Straight down onto the top: met at y = 0.5, the normal up.
    let down = Ray3D {
        origin: Vec3::new(10.5, 5.0, 0.0),
        direction: Vec3::NEG_Y,
    };
    let hit = super::ray(&at, &down, 100.0).expect("the top");
    assert!((hit.point.y - 0.5).abs() < 1.0e-5, "{}", hit.point);
    assert!((hit.distance - 4.5).abs() < 1.0e-5);
    assert!(hit.normal.distance(Vec3::Y) < 1.0e-5);
    // Along the turned long axis onto the end face: its normal is the
    // turned +X, unstretched.
    let long = turn * Vec3::X;
    let along = Ray3D {
        origin: Vec3::new(10.0, 0.0, 0.0) + long * 10.0,
        direction: -long,
    };
    let hit = super::ray(&at, &along, 100.0).expect("the end face");
    assert!((hit.distance - 8.0).abs() < 1.0e-4, "{}", hit.distance);
    assert!(hit.normal.distance(long) < 1.0e-5, "{}", hit.normal);
    // A plane tilted 45° about Z, then stretched twice as wide in the
    // world: its slope is 1 in 2, so its normal is (−1, 2, 0)/√5 — what
    // the inverse transpose gives, not the model matrix's (−2, 1, 0)/√5.
    let plane = BuiltinMesh::Plane.generate();
    let tilted = placed(
        &plane,
        Affine3A::from_scale(Vec3::new(2.0, 1.0, 1.0))
            * Affine3A::from_rotation_z(45f32.to_radians()),
    );
    let onto = Ray3D {
        origin: Vec3::new(0.2, 5.0, 0.0),
        direction: Vec3::NEG_Y,
    };
    let hit = super::ray(&tilted, &onto, 100.0).expect("the slope");
    assert!((hit.point.y - 0.1).abs() < 1.0e-5, "{}", hit.point);
    let slope = Vec3::new(-1.0, 2.0, 0.0).normalize();
    assert!(hit.normal.distance(slope) < 1.0e-5, "{}", hit.normal);
    // Behind the origin, past the reach, away from it, or through a
    // collapsed matrix: nothing.
    let away = Ray3D {
        origin: down.origin,
        direction: Vec3::Y,
    };
    assert_eq!(super::ray(&at, &away, 100.0), None);
    assert_eq!(super::ray(&at, &down, 4.0), None, "out of reach");
    let flat = placed(&cube, Affine3A::from_scale(Vec3::new(1.0, 0.0, 1.0)));
    assert_eq!(super::ray(&flat, &down, 100.0), None);
    // A cube scaled down to a tenth of a millimetre is small, not flat:
    // met on its top, 0.05 mm up.
    let tiny = placed(&cube, Affine3A::from_scale(Vec3::splat(1.0e-4)));
    let onto_tiny = Ray3D {
        origin: Vec3::new(0.0, 1.0, 0.0),
        direction: Vec3::NEG_Y,
    };
    let hit = super::ray(&tiny, &onto_tiny, 100.0).expect("the tiny cube");
    assert!((hit.point.y - 0.5e-4).abs() < 1.0e-8, "{}", hit.point);
}

#[test]
fn a_ray_from_an_orthographic_eye_kilometres_back_meets_the_plane_itself() {
    // An orthographic view's eye is some 5000 m back: `origin + t·d` that
    // far out is a fraction of a millimetre off the plane in f32; the
    // point met is rebuilt from where on the triangle it fell.
    let plane = BuiltinMesh::Plane.generate();
    let slope = ramp(&plane, 30.0);
    let normal = Quat::from_rotation_z(30f32.to_radians()) * Vec3::Y;
    let mut noise = Noise::new(1800);
    let mut worst = 0.0f32;
    for _ in 0..1000 {
        let x = uniform(&mut noise, -5.0, 5.0);
        let z = uniform(&mut noise, -5.0, 5.0);
        let target = Vec3::new(x, x * 30f32.to_radians().tan(), z);
        let direction = Vec3::new(
            uniform(&mut noise, -0.4, 0.4),
            -1.0,
            uniform(&mut noise, -0.4, 0.4),
        )
        .normalize();
        let ray = Ray3D {
            origin: target - direction * 5000.0,
            direction,
        };
        let hit = super::ray(&slope, &ray, 10_000.0).expect("the ramp");
        worst = worst.max(hit.point.dot(normal).abs());
    }
    assert!(worst <= 1.0e-5, "{worst} m off the plane");
}

/// A cube 1 m across centred at `at`, as a box in the world.
fn cube_box(at: Vec3) -> Aabb3 {
    Aabb3::new(at - Vec3::splat(0.5), at + Vec3::splat(0.5))
}

/// `builtin:plane` 20 m across, turned `degrees` about Z.
fn ramp(plane: &MeshData3D, degrees: f32) -> PlacedMesh3D<'_> {
    placed(
        plane,
        Affine3A::from_scale_rotation_translation(
            Vec3::splat(20.0),
            Quat::from_rotation_z(degrees.to_radians()),
            Vec3::ZERO,
        ),
    )
}

#[test]
fn a_cube_swept_down_lands_on_a_plane_and_on_a_ramp_by_its_lowest_corner() {
    let plane = BuiltinMesh::Plane.generate();
    let flat = ramp(&plane, 0.0);
    let start = cube_box(Vec3::new(0.3, 5.0, -0.2));
    let t = sweep(&flat, &start, Vec3::NEG_Y, 100.0).expect("the floor");
    assert!(
        (start.min.y - t).abs() <= 1.0e-4,
        "bottom at {}",
        start.min.y - t
    );

    let slope = ramp(&plane, 30.0);
    let t = sweep(&slope, &start, Vec3::NEG_Y, 100.0).expect("the ramp");
    // The ramp's height over x is x·tan 30°; the box's lowest corner over
    // it is the one at its downhill (−x) bottom edge.
    let height = |x: f32| x * 30f32.to_radians().tan();
    let corners = [
        Vec3::new(start.min.x, start.min.y - t, start.min.z),
        Vec3::new(start.max.x, start.min.y - t, start.min.z),
    ];
    let gaps = corners.map(|c| c.y - height(c.x));
    let lowest = gaps[0].min(gaps[1]);
    assert!(lowest.abs() <= 1.0e-3, "the lowest corner {lowest} m off");
    assert!(
        gaps.iter().all(|&g| g >= -1.0e-3),
        "a corner below: {gaps:?}"
    );
    // One ray from the middle would have sunk it: the middle's ground is
    // higher than the downhill corner's.
    assert!(height(0.3) > height(start.min.x) + 0.2);
}

#[test]
fn a_sweep_meets_nothing_away_from_it_and_is_not_stopped_by_what_it_already_cuts() {
    let plane = BuiltinMesh::Plane.generate();
    let flat = ramp(&plane, 0.0);
    let beside = cube_box(Vec3::new(30.0, 5.0, 0.0));
    assert_eq!(
        sweep(&flat, &beside, Vec3::NEG_Y, 100.0),
        None,
        "off the edge"
    );
    let above = cube_box(Vec3::new(0.0, 5.0, 0.0));
    assert_eq!(sweep(&flat, &above, Vec3::Y, 100.0), None, "the other way");
    assert_eq!(sweep(&flat, &above, Vec3::NEG_Y, 4.0), None, "out of reach");
    // A wall at x = 0 the box straddles: dropped, it slides down past it.
    let wall = ramp(&plane, 90.0);
    let straddling = cube_box(Vec3::new(0.0, 5.0, 0.0));
    assert_eq!(sweep(&wall, &straddling, Vec3::NEG_Y, 100.0), None);
    // Resting on the floor already: touching, zero to go.
    let resting = cube_box(Vec3::new(0.0, 0.5, 0.0));
    assert_eq!(sweep(&flat, &resting, Vec3::NEG_Y, 100.0), Some(0.0));
    // A point is swept as a ray.
    let point = Aabb3::new(Vec3::new(1.0, 2.0, 1.0), Vec3::new(1.0, 2.0, 1.0));
    let t = sweep(&flat, &point, Vec3::NEG_Y, 100.0).expect("a point drops");
    assert!((t - 2.0).abs() < 1.0e-5);
}

/// A mesh of `points` joined into `triangles`, placed where it was made.
fn mesh_of(points: &[[f32; 3]], triangles: &[[u32; 3]]) -> MeshData3D {
    let mut mesh = MeshData3D::default();
    for &position in points {
        mesh.vertices.push(Vertex3D {
            position,
            normal: [0.0, 1.0, 0.0],
            uv: [0.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
        });
    }
    mesh.indices = triangles.iter().flatten().copied().collect();
    mesh
}

#[test]
fn a_box_over_a_ridge_or_a_ramp_s_top_edge_lands_on_it_though_their_planes_reach_through_it() {
    // A 45° gable roof: its ridge along Z at y = 1, its eaves at x = ±1,
    // y = 0. A box 2 m wide half a metre over the ridge: both roof
    // planes, extended, pass up through it; the ridge stops it.
    let roof = mesh_of(
        &[
            [-1.0, 0.0, -2.0],
            [-1.0, 0.0, 2.0],
            [0.0, 1.0, -2.0],
            [0.0, 1.0, 2.0],
            [1.0, 0.0, -2.0],
            [1.0, 0.0, 2.0],
        ],
        &[[0, 1, 3], [0, 3, 2], [2, 3, 5], [2, 5, 4]],
    );
    let roof = placed(&roof, Affine3A::IDENTITY);
    let over_ridge = Aabb3::new(Vec3::new(-1.0, 1.5, -0.5), Vec3::new(1.0, 3.5, 0.5));
    let t = sweep(&roof, &over_ridge, Vec3::NEG_Y, 100.0).expect("the ridge");
    assert!((t - 0.5).abs() <= 1.0e-4, "fell {t}");
    // A 45° ramp up to x = 1, y = 1 and no further: a box over its top
    // edge, its plane through the box, lands on the edge.
    let ramp = mesh_of(
        &[
            [0.0, 0.0, -2.0],
            [0.0, 0.0, 2.0],
            [1.0, 1.0, -2.0],
            [1.0, 1.0, 2.0],
        ],
        &[[0, 1, 3], [0, 3, 2]],
    );
    let ramp = placed(&ramp, Affine3A::IDENTITY);
    let over_edge = Aabb3::new(Vec3::new(0.5, 1.5, -0.5), Vec3::new(2.5, 2.5, 0.5));
    let t = sweep(&ramp, &over_edge, Vec3::NEG_Y, 100.0).expect("the top edge");
    assert!((t - 0.5).abs() <= 1.0e-4, "fell {t}");
}

#[test]
fn the_nearest_vertex_lands_nearest_the_point_and_a_tie_goes_to_the_nearer() {
    let cube = BuiltinMesh::Cube.generate();
    let at = placed(&cube, Affine3A::from_translation(Vec3::new(0.0, 0.0, -5.0)));
    // Straight on, orthographic: x and y are the screen, −z the depth.
    let project = |p: Vec3| Some((Vec2::new(p.x, p.y), -p.z));
    let near = nearest_vertex(&at, project, Vec2::new(0.45, 0.6), 0.2).expect("a corner");
    assert!(near.position.distance(Vec3::new(0.5, 0.5, -4.5)) < 1.0e-6);
    assert!((near.distance - Vec2::new(0.05, 0.1).length()).abs() < 1.0e-6);
    assert_eq!(nearest_vertex(&at, project, Vec2::ZERO, 0.2), None);
    let behind = |_: Vec3| None;
    assert_eq!(nearest_vertex(&at, behind, Vec2::splat(0.5), 1.0), None);
}
