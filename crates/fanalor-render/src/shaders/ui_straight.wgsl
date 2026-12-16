// A UI panel's picture (stage 179a), made straight: its UI was drawn over
// nothing with the HUD's blending, which leaves each pixel's colour
// multiplied by its alpha. The 3D pass blends a surface's colour by its
// alpha once more, so here the alpha is divided back out — a soft edge
// over nothing keeps its colour rather than darkening. Loaded texel for
// pixel: the picture is drawn in the top-left corner of the scratch it
// is read from, at the size of the one written.
//
// A pixel nothing covers takes the alpha-weighted colour of the covered
// pixels around it, alpha left 0 ("dilation"): the 3D pass samples the
// texture with linear filtering, and between a covered pixel and a black
// transparent one it would blend the edge's colour towards black — a dark
// fringe round every shape once the panel is magnified. Past the
// picture's edges the scratch is transparent, so they add nothing.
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
    let here = vec2<i32>(position.xy);
    let texel = textureLoad(premultiplied, here, 0);
    if texel.a > 0.0 {
        return vec4<f32>(texel.rgb / texel.a, texel.a);
    }
    let last = vec2<i32>(textureDimensions(premultiplied)) - vec2<i32>(1);
    var around = vec4<f32>(0.0);
    for (var dy = -1; dy <= 1; dy += 1) {
        for (var dx = -1; dx <= 1; dx += 1) {
            let at = clamp(here + vec2<i32>(dx, dy), vec2<i32>(0), last);
            around += textureLoad(premultiplied, at, 0);
        }
    }
    if around.a > 0.0 {
        return vec4<f32>(around.rgb / around.a, 0.0);
    }
    return vec4<f32>(0.0);
}
