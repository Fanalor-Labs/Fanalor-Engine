//! A skinned character the skinning tests share: one leg, two joints, a
//! walk that bends its knee.

use super::{primitive, GltfBuilder};

/// How long [`Walker`]'s walk lasts, seconds: the knee bends a quarter
/// turn by half of it and holds there to the end, so a walk played once
/// rests bent.
pub const WALK_SECONDS: f32 = 1.0;

/// What [`GltfBuilder::add_walker`] made: the indices of its parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Walker {
    /// The leg's mesh.
    pub mesh: usize,
    /// The skin.
    pub skin: usize,
    /// The node drawing the leg (`"Leg"`, skinned).
    pub leg: usize,
    /// The upper joint (`"Hip"`, at the origin).
    pub hip: usize,
    /// The lower joint (`"Knee"`, a metre up, under the hip).
    pub knee: usize,
}

impl GltfBuilder {
    /// A leg standing on the origin: a strip 0.4 m wide and 2 m tall facing
    /// +Z, cut at every half metre, held by the hip below 0.5 m, by the knee
    /// from 1.5 m, and by both at the knee (1 m). Its skin binds the hip at
    /// the origin and the knee at `(0, 1, 0)`; the `"Walk"` animation
    /// turns the knee about +Z by 0, a quarter turn and a quarter turn at
    /// 0, ½ and 1 s (linear), so from halfway the foot is at `(−1, 1, 0)`.
    /// Two root nodes: the leg, drawn through `material`, and the hip with
    /// the knee under it.
    pub fn add_walker(&mut self, material: Option<usize>) -> Walker {
        let shares = [(0.0, 0.0), (0.5, 0.0), (1.0, 0.5), (1.5, 1.0), (2.0, 1.0)];
        let mut positions = Vec::new();
        let mut joints = Vec::new();
        let mut weights = Vec::new();
        for (y, knee) in shares {
            for x in [-0.2, 0.2] {
                positions.push([x, y, 0.0]);
                joints.push([0, 1, 0, 0]);
                weights.push([1.0 - knee, knee, 0.0, 0.0]);
            }
        }
        let mut indices = Vec::new();
        for i in 0..4u16 {
            let (a, b, c, d) = (2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 3);
            indices.extend([a, b, c, c, b, d]);
        }
        let positions = self.add_positions(&positions);
        let normals = self.add_vec3(&[[0.0, 0.0, 1.0]; 10]);
        let joints = self.add_joints(&joints);
        let weights = self.add_vec4(&weights);
        let indices = self.add_indices(&indices);
        let mesh = self.add_mesh(
            "Leg",
            &[primitive(
                &[
                    ("POSITION", positions),
                    ("NORMAL", normals),
                    ("JOINTS_0", joints),
                    ("WEIGHTS_0", weights),
                ],
                Some(indices),
                material,
            )],
        );
        let hip = self.nodes.len() + 1;
        let knee = hip + 1;
        let binds = self.add_mat4(&[identity(), translation([0.0, -1.0, 0.0])]);
        let skin = self.add_skin_json(format!(
            r#"{{"name":"Legs","joints":[{hip},{knee}],"skeleton":{hip},"inverseBindMatrices":{binds}}}"#
        ));
        let leg = self.add_node_json(format!(r#"{{"name":"Leg","mesh":{mesh},"skin":{skin}}}"#));
        self.add_node_json(format!(r#"{{"name":"Hip","children":[{knee}]}}"#));
        self.add_node_json(r#"{"name":"Knee","translation":[0,1,0]}"#);
        let times = self.add_scalars(&[0.0, WALK_SECONDS * 0.5, WALK_SECONDS]);
        let half = std::f32::consts::FRAC_PI_4;
        let turned = [0.0, 0.0, half.sin(), half.cos()];
        let values = self.add_vec4(&[[0.0, 0.0, 0.0, 1.0], turned, turned]);
        self.add_animation_json(format!(
            r#"{{"name":"Walk","samplers":[{{"input":{times},"output":{values}}}],
              "channels":[{{"sampler":0,"target":{{"node":{knee},"path":"rotation"}}}}]}}"#
        ));
        Walker {
            mesh,
            skin,
            leg,
            hip,
            knee,
        }
    }
}

fn identity() -> [f32; 16] {
    translation([0.0; 3])
}

/// A translation as a column-major 4×4: a joint's bind, or its inverse.
pub fn translation(t: [f32; 3]) -> [f32; 16] {
    let mut m = [0.0; 16];
    m[0] = 1.0;
    m[5] = 1.0;
    m[10] = 1.0;
    m[15] = 1.0;
    m[12] = t[0];
    m[13] = t[1];
    m[14] = t[2];
    m
}
