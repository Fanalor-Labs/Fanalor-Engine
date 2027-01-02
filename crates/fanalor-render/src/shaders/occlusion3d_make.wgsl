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
// What rises over a surface's plane by no more than this share of its distance
// is level with it, and by twice it counts whole. A device puts a corner at a
// 256th of a pixel, which lifts what is read a pixel and a half away by 0.3 %
// however far it is, twice that and more for a narrow one; a depth's last bit
// by less.
const LEVEL: f32 = 0.03;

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

// Whether what has depth `here` is where a surface through `near` and, twice
// as far, `far` comes to: on a plane a depth is linear over the picture, so
// past an edge it is not. Never by the sky, which is no surface.
fn runs_on(here: f32, near: f32, far: f32) -> bool {
    let comes_to = 2.0 * near - far;
    let metres = occlusion3d_metres(here);
    let apart = abs(occlusion3d_metres(comes_to) - metres);
    return near > 0.0 && far > 0.0 && comes_to > 0.0 && apart < occlusion3d_tolerance(metres);
}

// The ways along the surface at a pixel from it to the next along an axis:
// one where the surface is seen to run on, and two it may have where not.
struct Ways {
    level: vec3<f32>,
    steep: vec3<f32>,
    sure: bool,
};

// By the neighbour on whose side the surface runs on, so a point by a crease
// takes the side it is on. Where it does on neither, a row or two being all
// that is seen of it, it may be level with the picture, a wire or a leaf, or
// go on to the nearer neighbour within the radius, as a step's top does to its
// edge.
fn along(pixel: vec2<i32>, axis: vec2<i32>, here: vec3<f32>, depth: f32, size: vec2<i32>) -> Ways {
    let before = depth_at(pixel - axis, size);
    let after = depth_at(pixel + axis, size);
    let before_that = depth_at(pixel - axis * 2, size);
    let after_that = depth_at(pixel + axis * 2, size);
    let on_before = runs_on(depth, before, before_that) && !any(pixel < axis * 2);
    let on_after = runs_on(depth, after, after_that) && !any(pixel + axis * 2 >= size);
    let bent_before = abs(2.0 * before - before_that - depth);
    let bent_after = abs(2.0 * after - after_that - depth);
    let from_before = here - place(pixel - axis, before, size);
    let to_after = place(pixel + axis, after, size) - here;
    if on_before && (bent_before < bent_after || !on_after) {
        return Ways(from_before, from_before, true);
    }
    if on_after {
        return Ways(to_after, to_after, true);
    }
    let level = place(pixel + axis, depth, size) - here;
    let step_before = step_to(before, depth, any(pixel < axis));
    let step_after = step_to(after, depth, any(pixel + axis >= size));
    if min(step_before, step_after) > occlusion3d_view.params.x {
        return Ways(level, level, true);
    }
    return Ways(level, select(to_after, from_before, step_before < step_after), false);
}

// How many metres nearer or farther than `here` a neighbour is: past counting
// for the sky, and for one off the picture.
fn step_to(other: f32, here: f32, off_it: bool) -> f32 {
    let step = abs(occlusion3d_metres(other) - occlusion3d_metres(here));
    return select(step, 1.0e6, other <= 0.0 || off_it);
}

// An angle whose cosine may be a rounding past one.
fn angle(cosine: f32) -> f32 {
    return acos(clamp(cosine, -1.0, 1.0));
}

// The plane a slice is in, one side of it: how far from the view the
// surface's own plane is there, the way along that, and how much of the normal
// the slice holds.
struct Side {
    low: f32,
    way: vec3<f32>,
    share: f32,
};

// The cosine, to the view, of what rises at `pixel` seen from `here` on
// `side`; that of the surface's own plane where it is too far to count, or
// nothing. What is read lies at whole pixels, a little off the slice, so it
// counts by how far it is over the surface's plane and not by the angle it is
// seen at: a floor seen along it would darken itself. Off the slice it may
// also lie behind the point, where a hair over the plane is all the way up and
// a hair under is nothing: so near the plane it counts by its angle to it,
// which goes to nothing with its height. So does what is off the picture, the
// nearest of its edge standing for it, in no slice at all.
fn horizon(pixel: vec2<i32>, here: vec3<f32>, normal: vec3<f32>, side: Side, radius: f32, size: vec2<i32>) -> f32 {
    let at = clamp(pixel, vec2<i32>(0), size - 1);
    let depth = depth_at(at, size);
    let off = place(at, depth, size) - here;
    let apart = max(length(off), 1.0e-6);
    let counts = clamp((radius - apart) / (radius * (1.0 - FALLOFF_FROM)), 0.0, 1.0);
    let over = max(dot(off, normal), 0.0);
    let inside = atan2(over / side.share, dot(off, side.way));
    let outside = asin(min(over / apart, 1.0));
    let clear = clamp(over / (apart * LEVEL) - 1.0, 0.0, 1.0);
    // Chosen and not mixed by nothing: past the picture's edge what is read may
    // be the point itself, and D3D's `atan2(0, 0)` is not a number.
    let rises = select(outside, mix(outside, inside, clear), all(at == pixel) && clear > 0.0);
    let seen = cos(max(side.low - rises, 0.0));
    return mix(cos(side.low), seen, select(counts, 0.0, depth <= 0.0));
}

// The light between two horizons either side of the view, `h` from it, on a
// surface turned `n` in the plane: one side's.
fn arc(h: f32, n: f32) -> f32 {
    return 0.25 * (cos(n) + 2.0 * h * sin(n) - cos(2.0 * h - n));
}

// The share of the ambient a surface at `here` gets, whose ways over the
// picture are `right` and `down`.
fn seen_by(texel: vec2<i32>, here: vec3<f32>, right: vec3<f32>, down: vec3<f32>, size: vec2<i32>) -> f32 {
    let pixel = texel * 2;
    let flat_view = occlusion3d_view.view.w > 0.5;
    let view = select(-normalize(here), vec3<f32>(0.0, 0.0, 1.0), flat_view);
    var normal = cross(down, right);
    normal = normal * inverseSqrt(max(dot(normal, normal), 1.0e-30));
    normal = normal * select(-1.0, 1.0, dot(normal, view) >= 0.0);

    // How many pixels the radius covers here, and no more than the most.
    let a_metre = occlusion3d_view.view.z / select(-here.z, 1.0, flat_view);
    let reach = min(occlusion3d_view.params.x * a_metre, MOST_HEIGHT * f32(size.y));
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
        let share = max(length(in_plane), 1.0e-3);
        let cosine = clamp(dot(in_plane, view) / share, 0.0, 1.0);
        let n = angle(cosine) * select(-1.0, 1.0, dot(across, in_plane) >= 0.0);
        let forth = normalize(across) * cos(n) - view * sin(n);
        let side_ahead = Side(PI * 0.5 + n, forth, share);
        let side_behind = Side(PI * 0.5 - n, -forth, share);
        var ahead = cos(side_ahead.low);
        var behind = cos(side_behind.low);
        for (var i = 0; i < STEPS; i = i + 1) {
            let t = (f32(i) + shift) / f32(STEPS);
            // Closer together near the point, never on it.
            let out = vec2<i32>(round(way * (1.5 + t * t * max(reach - 1.5, 0.0))));
            ahead = max(ahead, horizon(pixel + out, here, normal, side_ahead, radius, size));
            behind = max(behind, horizon(pixel - out, here, normal, side_behind, radius, size));
        }
        seen = seen + share * (arc(-angle(behind), n) + arc(angle(ahead), n));
        // What an open plane gets in this slice: so one gets all of it
        // whichever slices were looked along.
        open = open + share * (arc(n - PI * 0.5, n) + arc(n + PI * 0.5, n));
    }
    let share_seen = select(1.0, clamp(seen / max(open, 1.0e-6), 0.0, 1.0), open > 1.0e-3);
    return mix(1.0, pow(share_seen, occlusion3d_view.params.y), shown);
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
    let right = along(pixel, vec2<i32>(1, 0), here, depth, size);
    let down = along(pixel, vec2<i32>(0, 1), here, depth, size);
    var seen = seen_by(texel, here, right.level, down.level, size);
    // A slope that is a guess does not darken: the lighter of the two.
    if !right.sure || !down.sure {
        seen = max(seen, seen_by(texel, here, right.steep, down.steep, size));
    }
    return occlusion3d_texel(seen, depth);
}

fn raw_at(texel: vec2<i32>, last: vec2<i32>) -> vec4<f32> {
    return textureLoad(raw_map, clamp(texel, vec2<i32>(0), last), 0);
}

// The mean of five texels along `axis`, the outer two half: of any four in a
// row each once, so the pattern is gone. Only of those on the surface `at` is
// on, told by the plane through it: the one that runs on a side, as `along`
// says, and level with the picture for what has none, a wire or a leaf.
fn blurred(at: vec2<i32>, axis: vec2<i32>) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(raw_map)) - 1;
    let middle = raw_at(at, last);
    let depth = occlusion3d_depth(middle);
    let tolerance = occlusion3d_tolerance(occlusion3d_metres(depth));
    var texels = array<vec4<f32>, 5>();
    for (var i = 0; i < 5; i = i + 1) {
        texels[i] = raw_at(at + axis * (i - 2), last);
    }
    let before = occlusion3d_depth(texels[1]);
    let after = occlusion3d_depth(texels[3]);
    let on_before = runs_on(depth, before, occlusion3d_depth(texels[0])) && !any(at < axis * 2);
    let on_after = runs_on(depth, after, occlusion3d_depth(texels[4])) && !any(at + axis * 2 > last);
    let down_before = depth - before;
    let down_after = after - depth;
    let take_before = on_before && (!on_after || abs(down_before) < abs(down_after));
    let slope = select(select(0.0, down_after, on_after), down_before, take_before);
    var seen = middle.x;
    var total = 1.0;
    for (var i = -2; i <= 2; i = i + 1) {
        let other = texels[i + 2];
        let other_at = at + axis * i;
        let other_depth = occlusion3d_depth(other);
        let inside = all(other_at >= vec2<i32>(0)) && all(other_at <= last) && i != 0 && other_depth > 0.0;
        let apart = abs(occlusion3d_metres(other_depth) - occlusion3d_metres(depth + slope * f32(i)));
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
