//! The CPU mesh ray the 3D view's surface snap casts every frame of a drag
//! (stage 180): one ray against a 100 000-triangle heightfield, through
//! its box, so every triangle is tested — the cost of a level's ground
//! with no BVH.

use fanalor_render::glam::{Affine3A, Vec3};
use fanalor_render::render3d::{MeshData3D, Vertex3D};
use fanalor_scene::camera3d::Ray3D;
use fanalor_scene::mesh_ray::{self, PlacedMesh3D};

use super::{Bench, Outcome};
use crate::harness::{iter, measure};

/// Quads across and deep: 250 × 200 quads, two triangles each.
const QUADS: (u32, u32) = (250, 200);

pub(super) fn benches() -> Vec<Bench> {
    let triangles = QUADS.0 * QUADS.1 * 2;
    vec![Bench::new(
        format!("mesh_ray/{}k-triangles", triangles / 1000),
        30.0,
        |config| {
            let ground = heightfield();
            let Some(bounds) = ground.bounds() else {
                return Outcome::Failed("the heightfield has no vertices".to_owned());
            };
            let placed = PlacedMesh3D {
                mesh: &ground,
                bounds,
                model: Affine3A::IDENTITY,
            };
            // Down onto the middle from above: through the box, so every
            // triangle is tried.
            let ray = Ray3D {
                origin: Vec3::new(125.3, 50.0, 100.7),
                direction: Vec3::NEG_Y,
            };
            if mesh_ray::ray(&placed, &ray, 1000.0).is_none() {
                return Outcome::Failed("the ray missed the ground".to_owned());
            }
            measure(config, 1, iter(|| mesh_ray::ray(&placed, &ray, 1000.0))).into()
        },
    )]
}

/// A metre-spaced ground of [`QUADS`] quads, rolling a metre up and down.
fn heightfield() -> MeshData3D {
    let (w, d) = QUADS;
    let mut mesh = MeshData3D::default();
    for z in 0..=d {
        for x in 0..=w {
            let y = (x as f32 * 0.3).sin() * (z as f32 * 0.2).cos();
            mesh.vertices.push(Vertex3D {
                position: [x as f32, y, z as f32],
                normal: [0.0, 1.0, 0.0],
                uv: [0.0, 0.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
            });
        }
    }
    let row = w + 1;
    for z in 0..d {
        for x in 0..w {
            let a = z * row + x;
            mesh.indices
                .extend([a, a + row, a + row + 1, a, a + row + 1, a + 1]);
        }
    }
    mesh
}
