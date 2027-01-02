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

@group(0) @binding(11) var<uniform> occlusion3d_view: Occlusion3DGpu;

// A depth of the target's, in metres before the eye: no more than a thousand
// kilometres, whose square and its square again a float still holds. Where
// nothing was drawn the depth is 0, which is the far plane where there is one:
// ask that first.
fn occlusion3d_metres(depth: f32) -> f32 {
    let d = occlusion3d_view.depth;
    return min((d.x * depth + d.y) / max(d.z * depth + d.w, 1.0e-12), 1.0e6);
}

// How far apart two depths of one surface may come out, `metres` away: a
// tenth of the radius, and a share of the distance for a depth's own steps,
// coarse far away on OpenGL.
fn occlusion3d_tolerance(metres: f32) -> f32 {
    return 0.1 * occlusion3d_view.params.x + 0.005 * metres;
}

// The depth a texel of the occlusion was made at, in its last three bytes:
// all but the last seven of its bits (`occlusion3d_texel`).
fn occlusion3d_depth(texel: vec4<f32>) -> f32 {
    let bytes = vec3<u32>(texel.yzw * 255.0 + 0.5);
    return bitcast<f32>((bytes.x << 23u) | (bytes.y << 15u) | (bytes.z << 7u));
}
