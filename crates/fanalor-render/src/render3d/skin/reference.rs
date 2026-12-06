//! The skinned blend on the CPU: what `skin3d.wgsl` computes per vertex,
//! for the tests to hold the GPU to and for the editor to measure by.

use glam::{Affine3A, Mat3A, Vec3, Vec3A};

use super::palette::JointPalette3D;
use super::vertex::SkinVertex3D;
use crate::render3d::vertex::Vertex3D;

/// The matrix `skin` poses its vertex by: its joints' matrices in
/// `palette` weighted, plus the identity times the weight left over — so
/// a vertex no joint holds, or a joint past the palette, stays with the
/// mesh. The shader's `skin3d_blend`, term for term.
pub fn skin_matrix(skin: &SkinVertex3D, palette: &JointPalette3D) -> Affine3A {
    let skin = skin.sanitized();
    let weights = skin.unit_weights();
    let mut linear = Mat3A::ZERO;
    let mut translation = Vec3A::ZERO;
    for (joint, weight) in skin.joints.iter().zip(weights) {
        let m = palette.matrix(usize::from(*joint));
        linear += m.matrix3 * weight;
        translation += m.translation * weight;
    }
    let rigid = (1.0 - weights.iter().sum::<f32>()).max(0.0);
    Affine3A {
        matrix3: linear + Mat3A::IDENTITY * rigid,
        translation,
    }
}

/// Each of `vertices` posed by the joint weights beside it in `skin` and
/// the matrices of `palette`: positions in the mesh's own space, as the
/// GPU places them before the instance does. A vertex with no skin entry
/// (a stream shorter than the mesh) stays where it is.
pub fn deform(vertices: &[Vertex3D], skin: &[SkinVertex3D], palette: &JointPalette3D) -> Vec<Vec3> {
    vertices
        .iter()
        .enumerate()
        .map(|(at, v)| {
            let p = Vec3::from(v.position);
            skin.get(at)
                .map_or(p, |s| skin_matrix(s, palette).transform_point3(p))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use glam::Quat;

    use super::*;

    fn vertex(x: f32, y: f32) -> Vertex3D {
        Vertex3D {
            position: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0; 2],
            tangent: [1.0, 0.0, 0.0, 1.0],
        }
    }

    /// A strip along +x from 0 to 2: joint 0 at the origin holds the first
    /// half, joint 1 at x = 1 the second, the middle shared.
    fn strip() -> (Vec<Vertex3D>, Vec<SkinVertex3D>) {
        // Joint 1's share at each x.
        let xs = [(0.0, 0.0), (0.5, 0.0), (1.0, 0.5), (1.5, 0.5), (2.0, 1.0)];
        let mut vertices = Vec::new();
        let mut skin = Vec::new();
        for (x, w1) in xs {
            for y in [-0.1, 0.1] {
                vertices.push(vertex(x, y));
                skin.push(SkinVertex3D::new([0, 1, 0, 0], [1.0 - w1, w1, 0.0, 0.0]));
            }
        }
        (vertices, skin)
    }

    #[test]
    fn a_two_joint_strip_bends_where_its_joints_say() {
        let (vertices, skin) = strip();
        // Bound with joint 1 at x = 1; posed turned a quarter about z.
        let inverse_bind = Affine3A::from_translation(Vec3::new(-1.0, 0.0, 0.0));
        let posed = Affine3A::from_rotation_translation(
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            Vec3::new(1.0, 0.0, 0.0),
        );
        let palette = JointPalette3D::new(&[Affine3A::IDENTITY, posed * inverse_bind]).expect("2");
        let at = deform(&vertices, &skin, &palette);
        let expect = |i: usize, p: [f32; 3]| {
            assert!(
                at[i].abs_diff_eq(Vec3::from(p), 1e-4),
                "vertex {i}: {} where {p:?}",
                at[i]
            );
        };
        // Held by joint 0 alone: where it was.
        expect(0, [0.0, -0.1, 0.0]);
        expect(3, [0.5, 0.1, 0.0]);
        // The tip, held by joint 1 alone, turned up: (2, ±0.1) → (1 ∓ 0.1, 1).
        expect(8, [1.1, 1.0, 0.0]);
        expect(9, [0.9, 1.0, 0.0]);
        // Shared equally: the average of where each joint takes it —
        // (1.5, -0.1) unmoved and (1.1, 0.5) turned; at the joint, (1, -0.1)
        // and (1.1, 0).
        expect(6, [1.3, 0.2, 0.0]);
        expect(4, [1.05, -0.05, 0.0]);
        // At rest, nothing moves.
        let rest = JointPalette3D::identity(2).expect("2");
        let still = deform(&vertices, &skin, &rest);
        for (v, p) in vertices.iter().zip(still) {
            assert!(p.abs_diff_eq(Vec3::from(v.position), 1e-6));
        }
    }

    #[test]
    fn a_vertex_held_by_nothing_or_past_the_palette_stays_with_the_mesh() {
        let moved = JointPalette3D::new(&[Affine3A::from_translation(Vec3::X)]).expect("1");
        let rigid = skin_matrix(&SkinVertex3D::RIGID, &moved);
        assert_eq!(rigid, Affine3A::IDENTITY);
        let past = SkinVertex3D::new([9, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(skin_matrix(&past, &moved), Affine3A::IDENTITY);
        let held = SkinVertex3D::new([0, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]);
        assert!(skin_matrix(&held, &moved)
            .translation
            .abs_diff_eq(Vec3A::X, 1e-6));
    }
}
