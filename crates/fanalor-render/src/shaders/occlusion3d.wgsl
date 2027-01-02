// The opaque surfaces' depth, drawn before the 3D pass, and what is made of
// it (`render3d::ambient_occlusion`): the block both are read by, a depth in
// metres, and how the occlusion's texels hold the depth they were made at.
// Read by the lit surface, the particles and the passes that make it.

struct Occlusion3DGpu {
    // A depth in metres before the eye: (x·d + y) / (z·d + w).
    depth: vec4<f32>,
    // x, y: half the view's width and height a metre away (at any distance
    // when orthographic); z: how many pixels a metre covers there; w: 1 for
    // an orthographic view.
    view: vec4<f32>,
    // x: how far the occlusion looks, in metres; y: its intensity; z: 1 when
    // surfaces read it; w: 1 when there is a depth to fade particles by.
    params: vec4<f32>,
};

@group(0) @binding(11) var<uniform> occlusion3d: Occlusion3DGpu;

// A depth of the target's, in metres before the eye: far past everything
// where nothing was drawn.
fn occlusion3d_metres(depth: f32) -> f32 {
    let d = occlusion3d.depth;
    return (d.x * depth + d.y) / max(d.z * depth + d.w, 1.0e-12);
}

// How far apart two depths of one surface may come out, `metres` away: a
// tenth of the radius, and a share of the distance for a depth's own steps,
// coarse far away on OpenGL.
fn occlusion3d_tolerance(metres: f32) -> f32 {
    return 0.1 * occlusion3d.params.x + 0.005 * metres;
}

// A texel of the occlusion: how much of the ambient is seen, and the depth it
// was made at, all but the last seven of its bits. Four bytes, so that every
// backend can draw it.
fn occlusion3d_texel(seen: f32, depth: f32) -> vec4<f32> {
    let bits = bitcast<u32>(depth) >> 7u;
    let bytes = vec3<u32>(bits >> 16u, bits >> 8u, bits) & vec3<u32>(255u);
    return vec4<f32>(seen, vec3<f32>(bytes) / 255.0);
}

// The depth a texel was made at.
fn occlusion3d_depth(texel: vec4<f32>) -> f32 {
    let bytes = vec3<u32>(texel.yzw * 255.0 + 0.5);
    return bitcast<f32>((bytes.x << 23u) | (bytes.y << 15u) | (bytes.z << 7u));
}
