// The surface prelude's ID pass: it follows surface3d.wgsl (`VertexIn`,
// `InstanceIn`, `VertexOut`, `vertex_out`) in the composed prelude
// (`shader::SURFACE_3D`).
//
// The editor's ID pass (stage 146): the vertex as the main pass places
// it, and the id its instance is named by in the pass's own buffer
// (`PICK_ID_LOCATION`, the last of WebGL2's sixteen attributes).
// Below this alpha a blended surface is not picked: it barely shows.
const ID_ALPHA_FLOOR: f32 = 0.05;

struct IdVertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) tint: vec4<f32>,
    @location(5) @interpolate(flat, either) lights: vec3<u32>,
    @location(6) @interpolate(flat, either) id: u32,
};

@vertex
fn vs_id(vertex: VertexIn, instance: InstanceIn, @location(15) id: u32) -> IdVertexOut {
    return id_out(vertex_out(vertex, instance), id);
}

// An ID pass's vertex output: the main pass's `v` and the instance's `id`.
fn id_out(v: VertexOut, id: u32) -> IdVertexOut {
    var out: IdVertexOut;
    out.clip = v.clip;
    out.world = v.world;
    out.normal = v.normal;
    out.tangent = v.tangent;
    out.uv = v.uv;
    out.tint = v.tint;
    out.lights = v.lights;
    out.id = id;
    return out;
}

// The main pass's vertex output of an ID pass's, for `surface_input`.
fn id_vertex(in: IdVertexOut) -> VertexOut {
    var out: VertexOut;
    out.clip = in.clip;
    out.world = in.world;
    out.normal = in.normal;
    out.tangent = in.tangent;
    out.uv = in.uv;
    out.tint = in.tint;
    out.lights = in.lights;
    return out;
}

// What an ID pass's pixel holds: the id, and the fragment's depth's bits
// (WebGL2 cannot copy a depth texture to a buffer, so the depth rides in
// the colour). Four channels: the pick's target is `Rgba32Uint`, the only
// unsigned format WebGL2 surely reads back; the outline's one-channel mask
// keeps the first.
fn id_texel(in: IdVertexOut) -> vec4<u32> {
    return vec4<u32>(in.id, bitcast<u32>(in.clip.z), 0u, 0u);
}
