// The ambient occlusion where a surface is lit. Follows occlusion3d.wgsl.

// Half the view's size; white where there is none, which the block says.
@group(0) @binding(10) var occlusion3d_map: texture_2d<f32>;

// How much of the ambient reaches the fragment past what is round it: set by
// the entry points of what is in the depth it is made from — the opaque and
// the cut out — and 1 for the blended, which are not.
var<private> occlusion3d_seen: f32 = 1.0;

// The occlusion at a fragment: of the four texels round it, those made on its
// own surface. They are told by their depth, held against the plane the
// fragment lies in, so a floor seen along it finds its own and a wall does
// not take the dark of what stands before it.
fn occlusion3d_at(at: vec4<f32>) -> f32 {
    if occlusion3d_view.params.z < 0.5 {
        return 1.0;
    }
    let slope = vec2<f32>(dpdx(at.z), dpdy(at.z));
    let here = occlusion3d_metres(at.z);
    let tolerance = occlusion3d_tolerance(here);
    let pixel = vec2<i32>(at.xy);
    let last = vec2<i32>(textureDimensions(occlusion3d_map)) - 1;
    // A texel was made at the even pixel: an odd one is half way to the next.
    let between = vec2<f32>(pixel & vec2<i32>(1)) * 0.5;
    // Where none is on it: a gap finer than the texels is as dark as what is
    // round it and nearer, and a wire before all of them keeps its light.
    var seen = 1.0e-5;
    var total = 1.0e-5;
    for (var i = 0; i < 4; i = i + 1) {
        let corner = vec2<i32>(i & 1, i >> 1u);
        let texel_at = min((pixel >> vec2<u32>(1u)) + corner, last);
        let texel = textureLoad(occlusion3d_map, texel_at, 0);
        let plane = at.z + dot(slope, vec2<f32>(texel_at * 2 - pixel));
        let behind = occlusion3d_metres(occlusion3d_depth(texel)) - occlusion3d_metres(plane);
        let near = mix(1.0 - between, between, vec2<f32>(corner));
        let before = select(0.0, 1.0e-3, behind < -tolerance);
        let weight = near.x * near.y * max(clamp(1.0 - abs(behind) / tolerance, 0.0, 1.0), before);
        seen = seen + texel.x * weight;
        total = total + weight;
    }
    return seen / total;
}

// What an entry point of a surface in the depth begins with.
fn occlusion3d_see(at: vec4<f32>) {
    occlusion3d_seen = select(occlusion3d_at(at), 1.0, standard.flags.w > 0.5);
}
