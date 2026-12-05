//! The box a posed skinned mesh is culled by, from the boxes of what each
//! joint holds at bind.

use super::palette::{JointPalette3D, MAX_JOINTS};
use super::vertex::SkinVertex3D;
use crate::render3d::bounds::Aabb3;
use crate::render3d::vertex::Vertex3D;

/// Each joint's box round the vertices it gives weight to, in the mesh's
/// bind space, and the box of those left (partly) with the mesh — made
/// once per mesh, posed each frame by [`posed`](Self::posed). Godot's
/// per-bone skin AABBs, and Bevy's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkinBounds3D {
    /// By joint index, up to the highest a vertex gives weight to.
    joints: Vec<Option<Aabb3>>,
    /// Round the vertices whose weights sum under one.
    rigid: Option<Aabb3>,
}

impl SkinBounds3D {
    /// The boxes of `vertices` held as `skin` says, beside them; `None`
    /// when the stream is empty or not one an entry per vertex.
    pub fn of(vertices: &[Vertex3D], skin: &[SkinVertex3D]) -> Option<Self> {
        if skin.is_empty() || skin.len() != vertices.len() {
            return None;
        }
        let mut out = Self::default();
        let grow = |slot: &mut Option<Aabb3>, p: glam::Vec3| {
            *slot = Some(match *slot {
                Some(b) => Aabb3::new(b.min.min(p), b.max.max(p)),
                None => Aabb3::new(p, p),
            });
        };
        for (v, s) in vertices.iter().zip(skin) {
            let s = s.sanitized();
            let p = glam::Vec3::from(v.position);
            let mut held = 0u32;
            for i in 0..4 {
                if s.weights[i] == 0 {
                    continue;
                }
                held += u32::from(s.weights[i]);
                let joint = usize::from(s.joints[i]).min(MAX_JOINTS - 1);
                if out.joints.len() <= joint {
                    out.joints.resize(joint + 1, None);
                }
                grow(&mut out.joints[joint], p);
            }
            if held < u32::from(u16::MAX) {
                grow(&mut out.rigid, p);
            }
        }
        Some(out)
    }

    /// How many joints the mesh names: one past the highest index any
    /// vertex gives weight to. Its palette must reach that far
    /// ([`JointPalette3D::pad_to`]).
    pub fn joints_used(&self) -> usize {
        self.joints.len()
    }

    /// The box of the mesh posed by `palette`, in the mesh's own space:
    /// each joint's box moved by its matrix, and the rigid box, together.
    /// Every posed vertex is a weighted average of where its joints take
    /// it, each inside that joint's moved box, so it is inside their
    /// union. `None` when no vertex is held at all.
    pub fn posed(&self, palette: &JointPalette3D) -> Option<Aabb3> {
        let moved = self
            .joints
            .iter()
            .enumerate()
            .filter_map(|(j, b)| b.map(|b| b.transformed(&palette.matrix(j))));
        moved
            .chain(self.rigid)
            .reduce(|a, b| Aabb3::new(a.min.min(b.min), a.max.max(b.max)))
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Quat, Vec3};

    use super::super::reference::deform;
    use super::*;

    #[test]
    fn the_posed_bounds_contain_the_posed_vertices() {
        // A fan of vertices, each shared unevenly by three of four joints;
        // the joints posed far apart, turned and scaled.
        let mut vertices = Vec::new();
        let mut skin = Vec::new();
        for i in 0..64u16 {
            let t = f32::from(i) * 0.37;
            vertices.push(Vertex3D {
                position: [t.cos() * 2.0, t.sin(), f32::from(i % 7) * 0.3],
                normal: [0.0, 1.0, 0.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            });
            let w = [f32::from(i % 5), f32::from(i % 3), 1.0, 0.0];
            skin.push(SkinVertex3D::new([i % 4, (i + 1) % 4, (i + 2) % 4, 0], w));
        }
        skin[10] = SkinVertex3D::RIGID;
        let bounds = SkinBounds3D::of(&vertices, &skin).expect("a skinned mesh");
        assert_eq!(bounds.joints_used(), 4);
        let palette = JointPalette3D::new(&[
            Affine3A::from_translation(Vec3::new(5.0, 0.0, 0.0)),
            Affine3A::from_rotation_translation(Quat::from_rotation_x(1.2), Vec3::Y * -3.0),
            Affine3A::from_scale(Vec3::new(2.0, 0.5, 3.0)),
            Affine3A::from_rotation_z(2.5),
        ])
        .expect("4");
        let posed = bounds.posed(&palette).expect("held");
        let grown = Aabb3::new(posed.min - Vec3::splat(1e-5), posed.max + Vec3::splat(1e-5));
        for p in deform(&vertices, &skin, &palette) {
            assert!(
                p.cmpge(grown.min).all() && p.cmple(grown.max).all(),
                "{p} outside {posed:?}"
            );
        }
        // And it moves with the pose: the first joint's vertices went +x.
        let rest = SkinBounds3D::of(&vertices, &skin)
            .and_then(|b| b.posed(&JointPalette3D::default()))
            .expect("held");
        assert!(posed.max.x > rest.max.x + 2.0);
    }

    #[test]
    fn a_stream_that_does_not_match_its_mesh_has_no_bounds() {
        let v = Vertex3D {
            position: [0.0; 3],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0; 2],
            tangent: [1.0, 0.0, 0.0, 1.0],
        };
        assert!(SkinBounds3D::of(&[v, v], &[SkinVertex3D::RIGID]).is_none());
        assert!(SkinBounds3D::of(&[v], &[]).is_none());
    }
}
