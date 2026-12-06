// Skinning (stage 155): a skinned mesh's vertex carried by up to four of
// its skin's joints before the instance places it. It follows
// surface3d.wgsl (`VertexIn`, `InstanceIn`, `vertex_out`) and
// surface3d_id.wgsl (`id_out`) in the composed prelude;
// `render3d::skin::reference` is the same blend on the CPU, and the two
// must agree.
//
// The palette is a uniform array, not a storage buffer, so it runs on
// WebGL2: 256 joints of three `vec4`s, 12 KiB of WebGL2's 16 KiB block.
// Each skin's palette is bound at its own dynamic offset of one buffer.

// One joint's matrix, mesh space to mesh space: the rows of an affine
// 3×4, the translation in `w` — the instance's model matrix's layout.
struct Skin3DJoint {
    x: vec4<f32>,
    y: vec4<f32>,
    z: vec4<f32>,
};

struct Skin3DPalette {
    joints: array<Skin3DJoint, 256>,
};

@group(2) @binding(0) var<uniform> skin3d_palette: Skin3DPalette;

// The skinned stream beside the vertex: four joints and their weights,
// which sum to one, or to zero for a vertex no joint holds.
struct Skin3DIn {
    @location(12) joints: vec4<u32>,
    @location(13) weights: vec4<f32>,
};

// Joint `index` of the palette; an index past the array is the last
// entry (the draw list pads a skin to the joints its mesh names, so this
// only guards the read).
fn skin3d_joint(index: u32) -> Skin3DJoint {
    return skin3d_palette.joints[min(index, 255u)];
}

// The weighted sum of the four joints' matrices, and the identity times
// what weight is left — so a vertex no joint holds stays with the mesh.
// Written out term by term: no runtime index into a vector (FXC).
fn skin3d_blend(skin: Skin3DIn) -> Skin3DJoint {
    let w = skin.weights;
    let a = skin3d_joint(skin.joints.x);
    let b = skin3d_joint(skin.joints.y);
    let c = skin3d_joint(skin.joints.z);
    let d = skin3d_joint(skin.joints.w);
    let rigid = max(1.0 - (w.x + w.y + w.z + w.w), 0.0);
    var out: Skin3DJoint;
    out.x = a.x * w.x + b.x * w.y + c.x * w.z + d.x * w.w + vec4<f32>(rigid, 0.0, 0.0, 0.0);
    out.y = a.y * w.x + b.y * w.y + c.y * w.z + d.y * w.w + vec4<f32>(0.0, rigid, 0.0, 0.0);
    out.z = a.z * w.x + b.z * w.y + c.z * w.z + d.z * w.w + vec4<f32>(0.0, 0.0, rigid, 0.0);
    return out;
}

// `vertex` posed by `skin`: its position through the blend, its tangent
// through the blend's linear part, its normal through that part's
// cofactor — right angles kept under a joint's scale, turned outward when
// the blend mirrors — as the instance's normal matrix is built.
fn skin3d_vertex(vertex: VertexIn, skin: Skin3DIn) -> VertexIn {
    let m = skin3d_blend(skin);
    let p = vec4<f32>(vertex.position, 1.0);
    // The linear part's columns.
    let a = vec3<f32>(m.x.x, m.y.x, m.z.x);
    let b = vec3<f32>(m.x.y, m.y.y, m.z.y);
    let c = vec3<f32>(m.x.z, m.y.z, m.z.z);
    let cofactor = mat3x3<f32>(cross(b, c), cross(c, a), cross(a, b));
    let mirrored = dot(a, cross(b, c)) < 0.0;
    var out = vertex;
    out.position = vec3<f32>(dot(m.x, p), dot(m.y, p), dot(m.z, p));
    out.normal = (cofactor * vertex.normal) * select(1.0, -1.0, mirrored);
    let t = vertex.tangent.xyz;
    let handed = vertex.tangent.w * select(1.0, -1.0, mirrored);
    out.tangent = vec4<f32>(dot(m.x.xyz, t), dot(m.y.xyz, t), dot(m.z.xyz, t), handed);
    return out;
}

@vertex
fn vs_main_skinned(vertex: VertexIn, instance: InstanceIn, skin: Skin3DIn) -> VertexOut {
    return vertex_out(skin3d_vertex(vertex, skin), instance);
}

// `vs_shadow`'s, posed: flattened onto the cascade's near face.
@vertex
fn vs_shadow_skinned(vertex: VertexIn, instance: InstanceIn, skin: Skin3DIn) -> VertexOut {
    var out = vertex_out(skin3d_vertex(vertex, skin), instance);
    out.clip.z = max(out.clip.z, 0.0);
    return out;
}

// `vs_id`'s, posed: a skinned mesh is picked by the pixels it covers as
// drawn.
@vertex
fn vs_id_skinned(
    vertex: VertexIn,
    instance: InstanceIn,
    @location(15) id: u32,
    skin: Skin3DIn,
) -> IdVertexOut {
    return id_out(vertex_out(skin3d_vertex(vertex, skin), instance), id);
}
