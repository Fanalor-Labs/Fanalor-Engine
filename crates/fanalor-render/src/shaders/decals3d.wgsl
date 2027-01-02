// Decals laid on a surface between its `surface()` and its light: each a
// box in the world that paints what is inside it, looking down its −Y.
// Follows lamps3d.wgsl (`shader::SURFACE_3D`); `render3d::decals` is the CPU
// side. Its names say `3d`, as skin3d.wgsl's do: a material's own source
// shares their scope.

// One decal (`decals::uniform`).
struct Decal3DGpu {
    // The world into the box's own space, a row each: −½ to ½ inside.
    box_x: vec4<f32>,
    box_y: vec4<f32>,
    box_z: vec4<f32>,
    // rgb: its colour, linear; w: its opacity.
    color: vec4<f32>,
    // x: how much of its colour it gives off; y: how much of it a face
    // turned away loses; z: one over the length of `box_y.xyz`; w: 0 shows
    // its picture, 1 a disc, 2 a ring.
    look: vec4<f32>,
    // In its own metres: xy the box across and along; z the ring's width.
    size: vec4<f32>,
    // Its picture's cell of the atlas: xy the corner and z the side, in
    // texture coordinates; w the cell's last level, a texel.
    cell: vec4<f32>,
};

struct Decals3DGpu {
    // In the order they are laid.
    decals: array<Decal3DGpu, 64>,
    // Which decals fall on what names the set: 64 bits, two sets a vector.
    // The set 0 is never read.
    sets: array<vec4<u32>, 512>,
};

@group(0) @binding(7) var<uniform> decals3d: Decals3DGpu;
// The pictures, premultiplied, each in a square cell with its levels.
@group(0) @binding(8) var decal3d_atlas: texture_2d<f32>;

// `s` with the decals its instance takes laid over it, in order: paint
// over its colour, over what it gives off, and no metal where it covers.
// What a decal gives off is light of its own on an `unlit` surface too,
// which shows its base colour and no more.
// The derivatives are read first, in uniform control flow; the atlas at an
// explicit level, which may follow a branch.
fn decal3d_surface(s: Surface, in: SurfaceInput, unlit: bool) -> Surface {
    let across = dpdx(in.world);
    let down = dpdy(in.world);
    var out = s;
    let taken = in.light_list.z >> 16u;
    if taken != 0u {
        let pair = decals3d.sets[min(taken >> 1u, 511u)];
        var bits = select(pair.xy, pair.zw, (taken & 1u) == 1u);
        for (var i = 0u; i < 16u; i = i + 1u) {
            let low = bits.x != 0u;
            let word = select(bits.y, bits.x, low);
            if word != 0u {
                // The lowest bit, and where it is by a float's exponent:
                // GLSL ES 3.00 has no `findLSB`.
                let bit = word & (~word + 1u);
                bits = select(vec2<u32>(0u, word ^ bit), vec2<u32>(word ^ bit, bits.y), low);
                let at = (bitcast<u32>(f32(bit)) >> 23u) - 127u + select(32u, 0u, low);
                let paint = decal3d_paint(min(at, 63u), in, across, down);
                let left = 1.0 - paint.a;
                let glow = paint.rgb * decals3d.decals[min(at, 63u)].look.x;
                out.base_color = out.base_color * left + paint.rgb + select(vec3<f32>(0.0), glow, unlit);
                out.metallic = out.metallic * left;
                out.emissive = out.emissive * left + glow;
            }
        }
    }
    return out;
}

// What decal `index` lays at `in`, premultiplied, the point being
// `across` and `down` from its neighbours on the screen: nothing outside
// its box.
fn decal3d_paint(index: u32, in: SurfaceInput, across: vec3<f32>, down: vec3<f32>) -> vec4<f32> {
    let d = decals3d.decals[index];
    let p = decal3d_turned(d, in.world) + vec3<f32>(d.box_x.w, d.box_y.w, d.box_z.w);
    let dx = decal3d_turned(d, across);
    let dy = decal3d_turned(d, down);
    let wide = max(abs(dx) + abs(dy), vec3<f32>(1.0e-6));
    let inside = decal3d_inside(p, wide, vec3<f32>(0.5));
    // 1 for a face that looks up the box to 60° from it, 0 from 90° on.
    let facing = smoothstep(0.0, 0.5, dot(in.normal, d.box_y.xyz) * d.look.z);
    let covered = d.color.a * inside.y * mix(1.0, facing, d.look.y);
    if covered <= 0.0 {
        return vec4<f32>(0.0);
    }
    if d.look.w > 0.5 {
        let round = decal3d_round(d, p.xz, dx.xz, dy.xz, wide.xz);
        return vec4<f32>(d.color.rgb, 1.0) * (covered * round);
    }
    if inside.x * inside.z <= 0.0 {
        return vec4<f32>(0.0);
    }
    let texel = decal3d_picture(d.cell, p.xz + vec2<f32>(0.5), dx.xz, dy.xz);
    return texel * vec4<f32>(d.color.rgb, 1.0) * (covered * inside.x * inside.z);
}

// A direction of the world in the box's space.
fn decal3d_turned(d: Decal3DGpu, v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(d.box_x.xyz, v), dot(d.box_y.xyz, v), dot(d.box_z.xyz, v));
}

// How much of a pixel `wide` across at `p` is no farther than `reach` from
// the middle, along each axis: no more than the whole of that is of it, so
// what is smaller than a pixel fades as it covers less of one.
fn decal3d_inside(p: vec3<f32>, wide: vec3<f32>, reach: vec3<f32>) -> vec3<f32> {
    let covered = min((reach - abs(p)) / wide + 0.5, 2.0 * reach / wide);
    return clamp(covered, vec3<f32>(0.0), vec3<f32>(1.0));
}

// How much of a pixel at `p`, in the box's square, the disc or the ring
// that touches its sides covers: by the distance to its edge, in metres —
// exact for a circle, within the curve's own radius for an ellipse — over
// how much of it a pixel is, `wide` of the square.
fn decal3d_round(d: Decal3DGpu, p: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, wide: vec2<f32>) -> f32 {
    let half_size = d.size.xy * 0.5;
    let at = p * d.size.xy;
    let out = length(p) * 2.0;
    let slope = at / (half_size * half_size);
    let steep = length(slope);
    let centre = steep * min(half_size.x, half_size.y) < 1.0e-3;
    let past = select((out - 1.0) * out / max(steep, 1.0e-12), -min(half_size.x, half_size.y), centre);
    let along = slope / max(steep, 1.0e-12);
    let pixel = length(vec2<f32>(dot(along, dx * d.size.xy), dot(along, dy * d.size.xy)));
    let edge = vec2<f32>(past, past + d.size.z) / max(pixel, 1.0e-6);
    let disc = decal3d_ellipse(edge.x, p, wide, vec2<f32>(0.5));
    let hole = decal3d_ellipse(edge.y, p, wide, vec2<f32>(0.5) - d.size.z / d.size.xy);
    return select(disc, max(disc - hole, 0.0), d.look.w > 1.5);
}

// How much of a pixel `wide` across at `p` an ellipse of half sides `reach`
// covers, `edge` pixels outside it: by that alone while it is larger than
// the pixel, and as the box of its area where the pixel is the larger;
// nothing for one of no size.
fn decal3d_ellipse(edge: f32, p: vec2<f32>, wide: vec2<f32>, reach: vec2<f32>) -> f32 {
    let least = min(reach.x, reach.y);
    if least <= 0.0 {
        return 0.0;
    }
    // √π ⁄ 2: a square's side for a circle's width.
    let square = decal3d_inside(vec3<f32>(p, 0.0), vec3<f32>(wide, 1.0), vec3<f32>(reach * 0.886227, 1.0));
    let small = max(wide.x / reach.x, wide.y / reach.y) * 0.5;
    return mix(clamp(0.5 - edge, 0.0, 1.0), square.x * square.y, smoothstep(0.25, 0.5, small));
}

// The picture in `cell` at `uv`, 0 to 1 over it, premultiplied: up to four
// places along the way the surface leans from the view, as an anisotropic
// sampler reads — one reading the atlas so would take in the cells beside —
// each kept half a texel of its level from the cell's sides.
fn decal3d_picture(cell: vec4<f32>, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let long_x = dot(dx, dx) >= dot(dy, dy);
    let along = select(dy, dx, long_x);
    let most = max(length(along), 1.0e-9);
    let least = max(length(select(dx, dy, long_x)), 1.0e-9);
    let taps = clamp(ceil(most / least - 0.01), 1.0, 4.0);
    let level = clamp(log2(max(most / taps, 1.0e-9)) + cell.w, 0.0, cell.w);
    let edge = 0.5 * exp2(ceil(level) - cell.w);
    var sum = vec4<f32>(0.0);
    for (var i = 0u; i < 4u; i = i + 1u) {
        if f32(i) < taps {
            let tap = uv + along * ((f32(i) + 0.5) / taps - 0.5);
            let at = clamp(tap, vec2<f32>(edge), vec2<f32>(1.0 - edge));
            sum = sum + textureSampleLevel(decal3d_atlas, sky_sampler, cell.xy + at * cell.z, level);
        }
    }
    return sum / taps;
}
