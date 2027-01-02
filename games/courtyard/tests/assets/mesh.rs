//! Flat-shaded geometry built a shape at a time: boxes and upright prisms,
//! each face its own four vertices so its normal is its own.

use fanalor_testkit::gltf::{primitive, GltfBuilder};

/// Triangles under construction, positions and normals per vertex, and
/// texture coordinates where a picture is painted over them.
#[derive(Debug, Default, Clone)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u16>,
}

impl Mesh {
    /// A quad `a b c d`, counter-clockwise seen from where `normal` points.
    pub fn quad(&mut self, corners: [[f32; 3]; 4], normal: [f32; 3]) {
        let first = u16::try_from(self.positions.len()).expect("a small mesh");
        self.positions.extend(corners);
        self.normals.extend([normal; 4]);
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|i: u16| first + i));
    }

    /// An axis-aligned box from `min` to `max` of its eight corners alone,
    /// shared by its faces: what a collision node's box needs.
    pub fn block(&mut self, min: [f32; 3], max: [f32; 3]) {
        let first = u16::try_from(self.positions.len()).expect("a small mesh");
        for i in 0..8 {
            let pick = |k: usize| if i & (1 << k) == 0 { min[k] } else { max[k] };
            self.positions.push([pick(0), pick(1), pick(2)]);
        }
        // Corner i has x from bit 0, y from bit 1, z from bit 2; each face
        // counter-clockwise from outside.
        const FACES: [[u16; 4]; 6] = [
            [1, 3, 7, 5],
            [0, 4, 6, 2],
            [2, 6, 7, 3],
            [0, 1, 5, 4],
            [4, 5, 7, 6],
            [0, 2, 3, 1],
        ];
        for [a, b, c, d] in FACES {
            self.indices
                .extend([a, b, c, a, c, d].map(|i: u16| first + i));
        }
    }

    /// An axis-aligned box from `min` to `max`, all six faces.
    pub fn cuboid(&mut self, min: [f32; 3], max: [f32; 3]) {
        let [x0, y0, z0] = min;
        let [x1, y1, z1] = max;
        self.quad(
            [[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]],
            [1.0, 0.0, 0.0],
        );
        self.quad(
            [[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]],
            [-1.0, 0.0, 0.0],
        );
        self.quad(
            [[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]],
            [0.0, 1.0, 0.0],
        );
        self.quad(
            [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
            [0.0, -1.0, 0.0],
        );
        self.quad(
            [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
            [0.0, 0.0, 1.0],
        );
        self.quad(
            [[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]],
            [0.0, 0.0, -1.0],
        );
    }

    /// A box of `half` extents about `centre`, turned `angle` radians
    /// about z (counter-clockwise seen from +z), all six faces.
    pub fn tilted(&mut self, centre: [f32; 3], half: [f32; 3], angle: f32) {
        let (sin, cos) = angle.sin_cos();
        let turn = |[x, y, z]: [f32; 3]| [x * cos - y * sin, x * sin + y * cos, z];
        let at = |p: [f32; 3]| {
            let [x, y, z] = turn(p);
            [centre[0] + x, centre[1] + y, centre[2] + z]
        };
        let [hx, hy, hz] = half;
        let start = self.positions.len();
        self.cuboid([-hx, -hy, -hz], [hx, hy, hz]);
        for position in &mut self.positions[start..] {
            *position = at(*position);
        }
        for normal in &mut self.normals[start..] {
            *normal = turn(*normal);
        }
    }

    /// An upright ring of `sides` panels about `centre` (x, z) from `y0`
    /// to `y1`, between radii `inner` and `outer`, with its top; an
    /// `inner` of zero is a solid prism, capped on top.
    pub fn ring(&mut self, centre: [f32; 2], inner: f32, outer: f32, y: [f32; 2], sides: u32) {
        let [cx, cz] = centre;
        let [y0, y1] = y;
        let at = |i: u32, r: f32| {
            let a = std::f32::consts::TAU * i as f32 / sides as f32;
            [cx + r * a.cos(), cz - r * a.sin()]
        };
        for i in 0..sides {
            let (a, b) = (at(i, outer), at(i + 1, outer));
            let mid = std::f32::consts::TAU * (i as f32 + 0.5) / sides as f32;
            let out = [mid.cos(), 0.0, -mid.sin()];
            self.quad(
                [
                    [a[0], y0, a[1]],
                    [b[0], y0, b[1]],
                    [b[0], y1, b[1]],
                    [a[0], y1, a[1]],
                ],
                out,
            );
            if inner > 0.0 {
                let (c, d) = (at(i, inner), at(i + 1, inner));
                self.quad(
                    [
                        [d[0], y0, d[1]],
                        [c[0], y0, c[1]],
                        [c[0], y1, c[1]],
                        [d[0], y1, d[1]],
                    ],
                    [-out[0], 0.0, -out[2]],
                );
                self.quad(
                    [
                        [c[0], y1, c[1]],
                        [a[0], y1, a[1]],
                        [b[0], y1, b[1]],
                        [d[0], y1, d[1]],
                    ],
                    [0.0, 1.0, 0.0],
                );
            } else {
                // A fan's wedge, as a quad folded onto the centre.
                self.quad(
                    [
                        [cx, y1, cz],
                        [a[0], y1, a[1]],
                        [b[0], y1, b[1]],
                        [cx, y1, cz],
                    ],
                    [0.0, 1.0, 0.0],
                );
            }
        }
    }
}

/// A standard material of `colour` (linear) and `roughness`.
pub fn material(builder: &mut GltfBuilder, name: &str, colour: [f32; 3], roughness: f32) -> usize {
    let [r, g, b] = colour;
    builder.add_material_json(format!(
        r#"{{"name":"{name}","pbrMetallicRoughness":{{"baseColorFactor":[{r},{g},{b},1],"metallicFactor":0,"roughnessFactor":{roughness}}}}}"#
    ))
}

/// `parts` (a material and its triangles each) as one mesh called `name`,
/// a primitive per part, on a node of the same name at `translation`.
pub fn node(
    builder: &mut GltfBuilder,
    name: &str,
    parts: &[(usize, &Mesh)],
    translation: [f32; 3],
) -> usize {
    let primitives: Vec<String> = parts
        .iter()
        .map(|(material, mesh)| {
            let positions = builder.add_positions(&mesh.positions);
            let normals = builder.add_vec3(&mesh.normals);
            let mut attributes = vec![("POSITION", positions), ("NORMAL", normals)];
            if !mesh.uvs.is_empty() {
                attributes.push(("TEXCOORD_0", builder.add_vec2(&mesh.uvs)));
            }
            let indices = builder.add_indices(&mesh.indices);
            primitive(&attributes, Some(indices), Some(*material))
        })
        .collect();
    let mesh = builder.add_mesh(name, &primitives);
    let [x, y, z] = translation;
    builder.add_node_json(format!(
        r#"{{"name":"{name}","mesh":{mesh},"translation":[{x},{y},{z}]}}"#
    ))
}

/// `shape`'s corners alone, as a mesh called `name` on a node of the same
/// name at `translation`, turned `angle` radians about z: a node named
/// for collision (`UBX_…`, `UCX_…`), never drawn, so it carries no
/// normals and no material.
pub fn collision_node(
    builder: &mut GltfBuilder,
    name: &str,
    shape: &Mesh,
    translation: [f32; 3],
    angle: f32,
) -> usize {
    let positions = builder.add_positions(&shape.positions);
    let indices = builder.add_indices(&shape.indices);
    let mesh = builder.add_mesh(
        name,
        &[primitive(&[("POSITION", positions)], Some(indices), None)],
    );
    let [x, y, z] = translation;
    let (sin, cos) = (angle / 2.0).sin_cos();
    builder.add_node_json(format!(
        r#"{{"name":"{name}","mesh":{mesh},"translation":[{x},{y},{z}],"rotation":[0,0,{sin},{cos}]}}"#
    ))
}
