//! MikkTSpace tangents, made when a primitive has no `TANGENT`.
//!
//! glTF asks for them: "When tangents are not specified, client
//! implementations SHOULD calculate tangents using default MikkTSpace
//! algorithms" — the algorithm the authoring tool baked its normal maps
//! against, so the map reads as it was painted.

use bevy_mikktspace::{generate_tangents, Geometry, TangentSpace};

use crate::vec3::{dot, normalize_or, scale, sub};

/// MikkTSpace tangents for an indexed triangle list.
///
/// glTF's UVs put `(0, 0)` at the image's top-left while MikkTSpace, like
/// the tools that bake normal maps, measures V upward: V is flipped on the
/// way in, so the bitangent `cross(normal, tangent) * w` points up the
/// image — glTF's convention, and the built-in meshes'. A vertex the
/// algorithm leaves without a tangent (a degenerate face with no
/// neighbour) gets any unit vector perpendicular to its normal.
pub(crate) fn generate(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    indices: &[u32],
) -> Vec<[f32; 4]> {
    let mut geometry = Triangles {
        positions,
        normals,
        uvs,
        indices,
        tangents: vec![None; positions.len()],
    };
    // The error type has no variants: generation cannot fail.
    if let Err(e) = generate_tangents(&mut geometry) {
        log::warn!("tangents could not be generated: {e}");
    }
    geometry
        .tangents
        .iter()
        .zip(normals)
        .map(|(tangent, normal)| tangent.unwrap_or_else(|| any_tangent(*normal)))
        .collect()
}

struct Triangles<'a> {
    positions: &'a [[f32; 3]],
    normals: &'a [[f32; 3]],
    uvs: &'a [[f32; 2]],
    indices: &'a [u32],
    tangents: Vec<Option<[f32; 4]>>,
}

impl Triangles<'_> {
    fn vertex(&self, face: usize, vert: usize) -> usize {
        self.indices[face * 3 + vert] as usize
    }
}

impl Geometry for Triangles<'_> {
    fn num_faces(&self) -> usize {
        self.indices.len() / 3
    }

    fn num_vertices_of_face(&self, _face: usize) -> usize {
        3
    }

    fn position(&self, face: usize, vert: usize) -> [f32; 3] {
        self.positions[self.vertex(face, vert)]
    }

    fn normal(&self, face: usize, vert: usize) -> [f32; 3] {
        self.normals[self.vertex(face, vert)]
    }

    fn tex_coord(&self, face: usize, vert: usize) -> [f32; 2] {
        let [u, v] = self.uvs[self.vertex(face, vert)];
        [u, 1.0 - v]
    }

    fn set_tangent(&mut self, tangent_space: Option<TangentSpace>, face: usize, vert: usize) {
        let vertex = self.vertex(face, vert);
        // A zero or non-finite tangent (degenerate UVs) is no tangent: the
        // vertex keeps any other face's, or gets one perpendicular to its
        // normal, rather than a NaN in the shader.
        if let Some(tangent) = tangent_space.map(|space| space.tangent_encoded()) {
            let [x, y, z, w] = tangent;
            let usable = tangent.iter().all(|c| c.is_finite()) && x * x + y * y + z * z > 1e-12;
            if usable {
                self.tangents[vertex] = Some([x, y, z, w]);
            }
        }
    }
}

/// A unit tangent perpendicular to `normal`, right-handed.
fn any_tangent(normal: [f32; 3]) -> [f32; 4] {
    let axis = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let along = sub(axis, scale(normal, dot(axis, normal)));
    let [x, y, z] = normalize_or(along, [1.0, 0.0, 0.0]);
    [x, y, z, 1.0]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vec3::cross;

    fn close(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-4)
    }

    /// A quad facing `normal`, its corners at `positions` with the UVs a
    /// glTF exporter writes, `(0, 0)` top-left.
    fn quad(positions: [[f32; 3]; 4], normal: [f32; 3], uvs: [[f32; 2]; 4]) -> Vec<[f32; 4]> {
        let normals = [normal; 4];
        generate(&positions, &normals, &uvs, &[0, 1, 2, 0, 2, 3])
    }

    #[test]
    fn a_wall_facing_the_viewer_gets_u_along_x_and_a_bitangent_up_the_image() {
        // Top-left, bottom-left, bottom-right, top-right; facing +Z.
        let tangents = quad(
            [
                [-1.0, 1.0, 0.0],
                [-1.0, -1.0, 0.0],
                [1.0, -1.0, 0.0],
                [1.0, 1.0, 0.0],
            ],
            [0.0, 0.0, 1.0],
            [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        );
        // The reference: +X along U, and cross(+Z, +X) = +Y is up the
        // image, so w = +1 — the built-in meshes' convention.
        for t in tangents {
            assert!(close(t, [1.0, 0.0, 0.0, 1.0]), "{t:?}");
        }
    }

    #[test]
    fn a_floor_and_its_mirror_image_differ_in_handedness() {
        // A floor facing +Y, the image's top towards −Z.
        let corners = [
            [-1.0, 0.0, -1.0],
            [-1.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 0.0, -1.0],
        ];
        let up = [0.0, 1.0, 0.0];
        let tangents = quad(
            corners,
            up,
            [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        );
        // cross(+Y, +X) = −Z, which is up the image: right-handed.
        for t in tangents {
            assert!(close(t, [1.0, 0.0, 0.0, 1.0]), "{t:?}");
        }
        // The image mirrored left to right: U runs along −X, and
        // cross(+Y, −X) = +Z points down the image, so w = −1.
        let mirrored = quad(
            corners,
            up,
            [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]],
        );
        for t in mirrored {
            assert!(close(t, [-1.0, 0.0, 0.0, -1.0]), "{t:?}");
        }
    }

    #[test]
    fn a_skewed_triangle_matches_the_textbook_tangent() {
        // A triangle in the XY plane whose UVs are sheared: the reference
        // is Lengyel's per-triangle tangent, T = (Δv2·e1 − Δv1·e2) / det,
        // with V measured upward as MikkTSpace does.
        let positions = [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [1.0, 1.5, 0.0]];
        let uvs = [[0.1, 0.9], [0.7, 0.8], [0.3, 0.2]];
        let normals = [[0.0, 0.0, 1.0]; 3];
        let tangents = generate(&positions, &normals, &uvs, &[0, 1, 2]);

        let up: Vec<[f32; 2]> = uvs.iter().map(|[u, v]| [*u, 1.0 - v]).collect();
        let e1 = sub(positions[1], positions[0]);
        let e2 = sub(positions[2], positions[0]);
        let (du1, dv1) = (up[1][0] - up[0][0], up[1][1] - up[0][1]);
        let (du2, dv2) = (up[2][0] - up[0][0], up[2][1] - up[0][1]);
        let det = du1 * dv2 - du2 * dv1;
        let t = normalize_or(sub(scale(e1, dv2 / det), scale(e2, dv1 / det)), [0.0; 3]);
        let b = sub(scale(e2, du1 / det), scale(e1, du2 / det));
        let w = if dot(cross([0.0, 0.0, 1.0], t), b) < 0.0 {
            -1.0
        } else {
            1.0
        };
        for got in tangents {
            assert!(close(got, [t[0], t[1], t[2], w]), "{got:?} vs {t:?} {w}");
        }
    }

    #[test]
    fn a_vertex_left_without_a_tangent_gets_a_perpendicular_one() {
        let t = any_tangent([0.0, 1.0, 0.0]);
        assert!(close(t, [1.0, 0.0, 0.0, 1.0]));
        let t = any_tangent([1.0, 0.0, 0.0]);
        assert!(dot([t[0], t[1], t[2]], [1.0, 0.0, 0.0]).abs() < 1e-6);
    }
}
