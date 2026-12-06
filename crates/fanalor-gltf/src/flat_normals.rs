//! Flat normals, made when a primitive has none.
//!
//! glTF asks for them: "When normals are not specified, client
//! implementations MUST calculate flat normals".

use crate::vec3::{cross, normalize_or, sub};

/// Gives every triangle its own three vertices with the triangle's normal:
/// the flat normals glTF asks for when a primitive has none. Unwelded,
/// because a vertex shared by two faces cannot hold both faces' normals;
/// a skinned primitive's joints and weights are unwelded with it.
pub(crate) fn flat_normals(
    positions: &mut Vec<[f32; 3]>,
    uvs: &mut Vec<[f32; 2]>,
    indices: &mut Vec<u32>,
    skin: (&mut Vec<[u16; 4]>, &mut Vec<[f32; 4]>),
) -> Vec<[f32; 3]> {
    let (joints, weights) = skin;
    let skinned = !joints.is_empty();
    let mut out_positions = Vec::with_capacity(indices.len());
    let mut out_uvs = Vec::with_capacity(indices.len());
    let mut out_joints = Vec::with_capacity(if skinned { indices.len() } else { 0 });
    let mut out_weights = Vec::with_capacity(if skinned { indices.len() } else { 0 });
    let mut normals = Vec::with_capacity(indices.len());
    for &[a, b, c] in indices.as_chunks::<3>().0 {
        let [a, b, c] = [a, b, c].map(|v| v as usize);
        let normal = face_normal(positions[a], positions[b], positions[c]);
        for v in [a, b, c] {
            out_positions.push(positions[v]);
            out_uvs.push(uvs[v]);
            if skinned {
                out_joints.push(joints[v]);
                out_weights.push(weights[v]);
            }
            normals.push(normal);
        }
    }
    *positions = out_positions;
    *uvs = out_uvs;
    *joints = out_joints;
    *weights = out_weights;
    *indices = (0..normals.len() as u32).collect();
    normals
}

/// The unit normal of a counter-clockwise triangle; +Y for a degenerate
/// one, so nothing downstream divides by zero.
fn face_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let u = sub(b, a);
    let v = sub(c, a);
    normalize_or(cross(u, v), [0.0, 1.0, 0.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_primitive_without_normals_is_unwelded_and_lit_flat() {
        let mut positions = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let mut uvs = vec![[0.0; 2]; 4];
        // Two triangles sharing an edge, at right angles.
        let mut indices = vec![0, 1, 2, 0, 3, 1];
        let normals = flat_normals(
            &mut positions,
            &mut uvs,
            &mut indices,
            (&mut Vec::new(), &mut Vec::new()),
        );
        assert_eq!(positions.len(), 6);
        assert_eq!(indices, vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(&normals[..3], &[[0.0, 0.0, 1.0]; 3]);
        assert_eq!(&normals[3..], &[[0.0, 1.0, 0.0]; 3]);
    }
}
