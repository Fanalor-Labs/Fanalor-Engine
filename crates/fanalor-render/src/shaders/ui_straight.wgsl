// A UI panel's picture (stage 179a), made straight: its UI was drawn over
// nothing with the HUD's blending, which leaves each pixel's colour
// multiplied by its alpha. The 3D pass blends a surface's colour by its
// alpha once more, so here the alpha is divided back out — a soft edge
// over nothing keeps its colour rather than darkening. Loaded texel for
// pixel: the drawn picture is the size of the one written.
//
// The source is the sRGB view, so values arrive linear, and the sRGB
// target encodes on write (docs/decisions/d003-*.md).

@group(0) @binding(0) var premultiplied: texture_2d<f32>;

// One triangle over the whole target.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let texel = textureLoad(premultiplied, vec2<i32>(position.xy), 0);
    let alpha = texel.a;
    let straight = vec4<f32>(texel.rgb / max(alpha, 1e-6), alpha);
    return select(vec4<f32>(0.0), straight, alpha > 0.0);
}
