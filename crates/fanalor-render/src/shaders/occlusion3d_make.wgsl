// The ambient occlusion made from the depth, at half the view's size, and
// its blur. Follows occlusion3d.wgsl.
//
// Jimenez's ground truth occlusion ("Practical Realtime Strategies for
// Accurate Indirect Occlusion", 2016): in each of a few planes through the
// eye and the point, how high the surfaces either side rise, and the share of
// the light from between them the surface gets, its cosine counted, in closed
// form. Which planes, and where along them the depth is read, turns over a
// square of four by four texels, which the blur takes the mean of.

@group(0) @binding(12) var depth_map: texture_2d<f32>;
// A nearest one: what WebGL2 reads a depth through (`textureLoad` is 0).
@group(0) @binding(13) var depth_sampler: sampler;
// What the blur reads.
@group(0) @binding(10) var raw_map: texture_2d<f32>;

const PI: f32 = 3.14159265358979;
const SLICES: i32 = 2;
const STEPS: i32 = 4;
// The most of the view's height the radius covers: a surface against the
// lens is looked round less far, not through a few reads far apart.
const MOST_HEIGHT: f32 = 0.15;
// From this share of the radius on, what occludes counts less, to nothing
// at the radius.
const FALLOFF_FROM: f32 = 0.4;

// A texel of the occlusion: how much of the ambient is seen, and the depth it
// was made at, all but the last seven of its bits. Four bytes, so that every
// backend can draw it.
fn occlusion3d_texel(seen: f32, depth: f32) -> vec4<f32> {
    let bits = bitcast<u32>(depth) >> 7u;
    let bytes = vec3<u32>(bits >> 16u, bits >> 8u, bits) & vec3<u32>(255u);
    return vec4<f32>(seen, vec3<f32>(bytes) / 255.0);
}

@vertex
fn vs_full(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    return vec4<f32>(corner * 4.0 - 1.0, 0.0, 1.0);
}

fn depth_at(pixel: vec2<i32>, size: vec2<i32>) -> f32 {
    let inside = clamp(pixel, vec2<i32>(0), size - 1);
    let uv = (vec2<f32>(inside) + 0.5) / vec2<f32>(size);
    return textureSampleLevel(depth_map, depth_sampler, uv, 0.0).r;
}

// Where what `pixel` shows at `depth` is, from the eye: X right, Y up, the
// view down −Z.
fn place(pixel: vec2<i32>, depth: f32, size: vec2<i32>) -> vec3<f32> {
    let ndc = (vec2<f32>(pixel) + 0.5) / vec2<f32>(size) * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let z = occlusion3d_metres(depth);
    let wide = select(z, 1.0, occlusion3d_view.view.w > 0.5);
    return vec3<f32>(ndc * occlusion3d_view.view.xy * wide, -z);
}

// The way along the surface at `pixel` from it to the next along `axis`, by
// the neighbour on whose side the depth runs straight: on a plane a depth is
// linear over the picture, so past an edge it is not, and a point by a crease
// takes the side it is on.
fn along(pixel: vec2<i32>, axis: vec2<i32>, here: vec3<f32>, depth: f32, size: vec2<i32>) -> vec3<f32> {
    let before = depth_at(pixel - axis, size);
    let after = depth_at(pixel + axis, size);
    let bent_before = abs(2.0 * before - depth_at(pixel - axis * 2, size) - depth);
    let bent_after = abs(2.0 * after - depth_at(pixel + axis * 2, size) - depth);
    let first = any(pixel < axis);
    let last = any(pixel + axis >= size);
    if (bent_before < bent_after && !first) || last {
        return here - place(pixel - axis, before, size);
    }
    return place(pixel + axis, after, size) - here;
}

// An angle whose cosine may be a rounding past one.
fn angle(cosine: f32) -> f32 {
    return acos(clamp(cosine, -1.0, 1.0));
}

// The cosine, to the view, of what rises at `pixel` seen from `here`; `low`,
// the surface's own plane, where it is too far to count. Off the picture the
// nearest of its edge stands for it: no longer in the same slice, it counts
// by how far it is over the surface's plane, or a floor seen along it would
// darken itself.
fn horizon(pixel: vec2<i32>, here: vec3<f32>, view: vec3<f32>, normal: vec3<f32>, low: f32, radius: f32, size: vec2<i32>) -> f32 {
    let at = clamp(pixel, vec2<i32>(0), size - 1);
    let off = place(at, depth_at(at, size), size) - here;
    let apart = max(length(off), 1.0e-6);
    let counts = clamp((radius - apart) / (radius * (1.0 - FALLOFF_FROM)), 0.0, 1.0);
    let over = asin(clamp(dot(off, normal) / apart, 0.0, 1.0));
    let seen = select(cos(angle(low) - over), dot(off / apart, view), all(at == pixel));
    return mix(low, seen, counts);
}

// The light between two horizons either side of the view, `h` from it, on a
// surface turned `n` in the plane: one side's.
fn arc(h: f32, n: f32) -> f32 {
    return 0.25 * (cos(n) + 2.0 * h * sin(n) - cos(2.0 * h - n));
}

@fragment
fn fs_occlusion(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(depth_map));
    let texel = vec2<i32>(at.xy);
    let pixel = texel * 2;
    let depth = depth_at(pixel, size);
    if depth <= 0.0 {
        return occlusion3d_texel(1.0, 0.0);
    }
    let here = place(pixel, depth, size);
    let flat_view = occlusion3d_view.view.w > 0.5;
    let view = select(-normalize(here), vec3<f32>(0.0, 0.0, 1.0), flat_view);
    let right = along(pixel, vec2<i32>(1, 0), here, depth, size);
    let down = along(pixel, vec2<i32>(0, 1), here, depth, size);
    var normal = cross(down, right);
    normal = normal * inverseSqrt(max(dot(normal, normal), 1.0e-30));
    normal = normal * select(-1.0, 1.0, dot(normal, view) >= 0.0);

    // How many pixels the radius covers here, and no more than the most.
    let a_metre = occlusion3d_view.view.z / select(-here.z, 1.0, flat_view);
    let asked = occlusion3d_view.params.x * a_metre;
    let reach = min(asked, MOST_HEIGHT * f32(size.y));
    let radius = reach / a_metre;
    // Nothing to see within a pixel or two: none of it from four on.
    let shown = clamp(reach * 0.5 - 1.0, 0.0, 1.0);

    let turn = f32((((texel.x + texel.y) & 3) << 2u) + (texel.x & 3)) / 16.0;
    let shift = (f32((texel.y - texel.x) & 3) + 0.5) / 4.0;
    var seen = 0.0;
    var open = 0.0;
    for (var slice = 0; slice < SLICES; slice = slice + 1) {
        let phi = (f32(slice) + turn) * (PI / f32(SLICES));
        // Over the picture, whose Y runs down.
        let way = vec2<f32>(cos(phi), sin(phi));
        let toward = vec3<f32>(way.x, -way.y, 0.0);
        // The plane through the eye, the point and that way: the normal in
        // it, and how far that is turned from the view.
        let across = toward - view * dot(toward, view);
        let axis = normalize(cross(across, view));
        let in_plane = normal - axis * dot(normal, axis);
        let share = length(in_plane);
        let cosine = clamp(dot(in_plane, view) / max(share, 1.0e-6), 0.0, 1.0);
        let n = angle(cosine) * select(-1.0, 1.0, dot(across, in_plane) >= 0.0);
        let low_ahead = cos(n + PI * 0.5);
        let low_behind = cos(n - PI * 0.5);
        var ahead = low_ahead;
        var behind = low_behind;
        for (var i = 0; i < STEPS; i = i + 1) {
            let t = (f32(i) + shift) / f32(STEPS);
            // Closer together near the point, never on it.
            let out = vec2<i32>(round(way * (1.5 + t * t * max(reach - 1.5, 0.0))));
            ahead = max(ahead, horizon(pixel + out, here, view, normal, low_ahead, radius, size));
            behind = max(behind, horizon(pixel - out, here, view, normal, low_behind, radius, size));
        }
        seen = seen + share * (arc(-angle(behind), n) + arc(angle(ahead), n));
        // What an open plane gets in this slice: so one gets all of it
        // whichever slices were looked along.
        open = open + share * (arc(n - PI * 0.5, n) + arc(n + PI * 0.5, n));
    }
    let share_seen = clamp(seen / max(open, 1.0e-6), 0.0, 1.0);
    return occlusion3d_texel(mix(1.0, pow(share_seen, occlusion3d_view.params.y), shown), depth);
}

fn raw_at(texel: vec2<i32>, last: vec2<i32>) -> vec4<f32> {
    return textureLoad(raw_map, clamp(texel, vec2<i32>(0), last), 0);
}

// The mean of five texels along `axis`, the outer two half: of any four in a
// row each once, so the pattern is gone. Only of those on the surface `at` is
// on, told by the plane through it.
fn blurred(at: vec2<i32>, axis: vec2<i32>) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(raw_map)) - 1;
    let middle = raw_at(at, last);
    let depth = occlusion3d_depth(middle);
    let tolerance = occlusion3d_tolerance(occlusion3d_metres(depth));
    let before = depth - occlusion3d_depth(raw_at(at - axis, last));
    let after = occlusion3d_depth(raw_at(at + axis, last)) - depth;
    let take_before = (abs(before) < abs(after) && !any(at < axis)) || any(at + axis > last);
    let slope = select(after, before, take_before);
    var seen = middle.x;
    var total = 1.0;
    for (var i = -2; i <= 2; i = i + 1) {
        let other_at = at + axis * i;
        let other = raw_at(other_at, last);
        let inside = all(other_at >= vec2<i32>(0)) && all(other_at <= last) && i != 0;
        let apart = abs(occlusion3d_metres(occlusion3d_depth(other)) - occlusion3d_metres(depth + slope * f32(i)));
        let near = select(1.0, 0.5, abs(i) == 2) * clamp(1.0 - apart / tolerance, 0.0, 1.0);
        let weight = select(0.0, near, inside);
        seen = seen + other.x * weight;
        total = total + weight;
    }
    return vec4<f32>(seen / total, middle.yzw);
}

@fragment
fn fs_blur_across(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return blurred(vec2<i32>(at.xy), vec2<i32>(1, 0));
}

@fragment
fn fs_blur_down(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return blurred(vec2<i32>(at.xy), vec2<i32>(0, 1));
}
