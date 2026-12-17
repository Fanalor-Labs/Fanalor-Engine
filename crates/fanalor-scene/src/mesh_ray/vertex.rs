//! A mesh's vertex nearest a point of the screen.

use fanalor_render::glam::{Vec2, Vec3};

use super::PlacedMesh3D;

/// Screen distances closer than this, in the screen's own units, are a
/// tie, broken by depth: the corners a cube's front and back share in an
/// orthographic view along its axis.
const TIE: f32 = 1.0e-3;

/// A vertex near a screen point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearVertex3D {
    /// The vertex, in the world.
    pub position: Vec3,
    /// How far from the point it lands on the screen.
    pub distance: f32,
    /// Its depth in front of the eye: what breaks a tie.
    pub depth: f32,
}

impl NearVertex3D {
    /// Whether this one is nearer than `other`: on the screen, then, a tie
    /// there, to the eye.
    pub fn nearer_than(&self, other: &Self) -> bool {
        if (self.distance - other.distance).abs() <= TIE {
            self.depth < other.depth
        } else {
            self.distance < other.distance
        }
    }
}

/// The vertex of `placed` that lands nearest `at` on the screen, within
/// `within` of it — each vertex taken to the screen by `project`, which
/// answers where it lands and its depth, or `None` behind the eye. Ties
/// go to the nearer the eye. `None` when no vertex lands that close.
pub fn nearest_vertex(
    placed: &PlacedMesh3D<'_>,
    project: impl Fn(Vec3) -> Option<(Vec2, f32)>,
    at: Vec2,
    within: f32,
) -> Option<NearVertex3D> {
    let mut best: Option<NearVertex3D> = None;
    for vertex in &placed.mesh.vertices {
        let position = placed.model.transform_point3(Vec3::from(vertex.position));
        let Some((screen, depth)) = project(position) else {
            continue;
        };
        let distance = screen.distance(at);
        if distance.is_nan() || distance > within {
            continue;
        }
        let near = NearVertex3D {
            position,
            distance,
            depth,
        };
        if best.is_none_or(|best| near.nearer_than(&best)) {
            best = Some(near);
        }
    }
    best
}
