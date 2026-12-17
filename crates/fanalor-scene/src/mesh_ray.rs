//! A mesh's own triangles against a ray, a moving box and a screen point:
//! what the editor's 3D snapping (stage 180) lands on — what is drawn, not
//! colliders, which a level may not have yet.
//!
//! On the CPU over a [`MeshData3D`]'s triangles, brute force behind the
//! mesh's box: a ray or a sweep that misses the box costs nothing, one that
//! crosses it tests every triangle (no BVH: the editor asks once a frame,
//! and the `mesh_ray/100k-triangles` bench keeps the cost in sight).
//! Every answer is in the world: the mesh is placed by a model matrix, so
//! one stored mesh serves each instance of it. A skinned mesh is met in
//! its bind pose.
//!
//! - [`ray`]: the nearest triangle a ray crosses, either face, with the
//!   triangle's normal turned to face the ray.
//! - [`sweep`]: how far a box can move along a direction before it first
//!   touches a triangle — separating axes per triangle, the box's three,
//!   the triangle's normal and the nine edge pairs (Ericson, *Real-Time
//!   Collision Detection* §5.5.8 with velocity, as Unreal's and PhysX's box
//!   sweeps against a mesh do).
//! - [`nearest_vertex`]: the vertex that lands nearest a point of the
//!   screen.

mod sweep;
#[cfg(test)]
mod tests;
mod vertex;

use fanalor_render::glam::{Affine3A, Vec3};
use fanalor_render::render3d::{Aabb3, MeshData3D};

pub use sweep::sweep;
pub use vertex::{nearest_vertex, NearVertex3D};

use crate::camera3d::Ray3D;

/// Below this a model matrix's determinant, over the product of its
/// three axes' lengths, is a matrix collapsed to a plane, a line or a
/// point: nothing drawn through it can be hit. Relative, so a mesh scaled
/// down to a tenth of a millimetre is still a solid.
const COLLAPSED: f32 = 1.0e-6;

/// A mesh placed in the world: its triangles, their box about its origin,
/// and the matrix that places it.
#[derive(Debug, Clone, Copy)]
pub struct PlacedMesh3D<'a> {
    /// The triangles.
    pub mesh: &'a MeshData3D,
    /// Their box in the mesh's own space: what a ray or a sweep is tested
    /// against first.
    pub bounds: Aabb3,
    /// Where the mesh is: its instance's world matrix.
    pub model: Affine3A,
}

impl PlacedMesh3D<'_> {
    /// The mesh's box in the world: loose for a turned mesh.
    pub fn world_bounds(&self) -> Aabb3 {
        self.bounds.transformed(&self.model)
    }

    /// Each triangle's three corners, in the world. A triangle whose
    /// index names no vertex is left out.
    pub fn world_triangles(&self) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        let place = |i: u32| {
            self.mesh
                .vertices
                .get(i as usize)
                .map(|v| self.model.transform_point3(Vec3::from(v.position)))
        };
        self.mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(move |&[a, b, c]| Some([place(a)?, place(b)?, place(c)?]))
    }

    /// Whether the model matrix is collapsed: nothing drawn through it has
    /// an area to meet.
    fn collapsed(&self) -> bool {
        let m = self.model.matrix3;
        let lengths = m.x_axis.length() * m.y_axis.length() * m.z_axis.length();
        let det = m.determinant();
        !(det.is_finite()
            && lengths.is_finite()
            && lengths > 0.0
            && det.abs() > COLLAPSED * lengths)
    }
}

/// Where a ray met a mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshHit3D {
    /// How far along the ray, metres.
    pub distance: f32,
    /// The point met, in the world.
    pub point: Vec3,
    /// The met triangle's normal in the world, unit length, turned to face
    /// back along the ray: the side the ray came from, whichever way the
    /// triangle winds.
    pub normal: Vec3,
    /// Which triangle: its first index's place in the index list, over 3.
    pub triangle: usize,
}

/// The nearest of `placed`'s triangles `ray` crosses within `max` metres
/// of its origin — either face, as a pick sees a plane from below — or
/// `None`. The box is tested first; the triangles are met in the mesh's
/// own space (the ray brought in through the inverse model), so a
/// distance there is a distance in the world.
pub fn ray(placed: &PlacedMesh3D<'_>, ray: &Ray3D, max: f32) -> Option<MeshHit3D> {
    if placed.collapsed() || !ray.origin.is_finite() || !ray.direction.is_finite() {
        return None;
    }
    let inverse = placed.model.inverse();
    let origin = inverse.transform_point3(ray.origin);
    let direction = inverse.transform_vector3(ray.direction);
    slab(&placed.bounds, origin, direction, max)?;
    let mut best: Option<(f32, usize, Vec3, Vec3)> = None;
    for (at, t) in placed.mesh.indices.as_chunks::<3>().0.iter().enumerate() {
        let corner = |i: u32| {
            placed
                .mesh
                .vertices
                .get(i as usize)
                .map(|v| Vec3::from(v.position))
        };
        let (Some(a), Some(b), Some(c)) = (corner(t[0]), corner(t[1]), corner(t[2])) else {
            continue;
        };
        let limit = best.map_or(max, |(d, ..)| d);
        if let Some((d, u, v)) = triangle(origin, direction, [a, b, c], limit) {
            let (ab, ac) = (b - a, c - a);
            best = Some((d, at, a + ab * u + ac * v, ab.cross(ac)));
        }
    }
    let (distance, triangle, local_point, local_normal) = best?;
    // Normals go through the inverse transpose: a squashed mesh's slopes
    // steepen, as its triangles do.
    let normal = inverse
        .matrix3
        .transpose()
        .mul_vec3a(local_normal.into())
        .normalize_or_zero();
    let normal = Vec3::from(normal);
    let normal = if normal.dot(ray.direction) > 0.0 {
        -normal
    } else {
        normal
    };
    Some(MeshHit3D {
        distance,
        // From where on the triangle it was met, not from `ray.at`: an
        // orthographic eye kilometres back puts that a fraction of a
        // millimetre off the plane, enough to sink what is snapped there.
        point: placed.model.transform_point3(local_point),
        normal,
        triangle,
    })
}

/// Where along `origin + t·direction` the box is entered, between 0 and
/// `max`: `None` when the line misses it there.
fn slab(bounds: &Aabb3, origin: Vec3, direction: Vec3, max: f32) -> Option<f32> {
    let (mut near, mut far) = (0.0f32, max);
    for axis in 0..3 {
        let (o, d) = (origin[axis], direction[axis]);
        let (lo, hi) = (bounds.min[axis], bounds.max[axis]);
        if d == 0.0 {
            if o < lo || o > hi {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo - o) / d, (hi - o) / d);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
        if near > far {
            return None;
        }
    }
    Some(near)
}

/// Möller and Trumbore's ray against one triangle, either face: the
/// distance along `direction` (in its own length) to the crossing, when it
/// is between 0 and `max`, and the crossing's barycentric `u` and `v`
/// (`a + u·(b − a) + v·(c − a)`).
fn triangle(
    origin: Vec3,
    direction: Vec3,
    [a, b, c]: [Vec3; 3],
    max: f32,
) -> Option<(f32, f32, f32)> {
    let (ab, ac) = (b - a, c - a);
    let p = direction.cross(ac);
    let det = ab.dot(p);
    if det.abs() <= f32::EPSILON * ab.length() * ac.length() * direction.length() {
        return None;
    }
    let inv = 1.0 / det;
    let s = origin - a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(ab);
    let v = direction.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = ac.dot(q) * inv;
    (t >= 0.0 && t <= max).then_some((t, u, v))
}
