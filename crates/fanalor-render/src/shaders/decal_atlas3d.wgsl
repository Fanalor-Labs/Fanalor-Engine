// A decal's picture drawn into one level of its cell of the atlas: the
// viewport is the cell, the picture stretched over it, read at the level
// of its own a texel of the cell covers. Each texel read is premultiplied
// before it is blended with the next, which a sampler does not do: what is
// see-through, whatever colour it has, is not mixed into what is not.

@group(0) @binding(0) var picture: texture_2d<f32>;

struct Corner {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // The picture's last level; signed, as GLSL takes a level.
    @location(1) @interpolate(flat) last: i32,
};

// Three vertices a triangle, the one drawn saying how many smaller levels
// the picture has: GLSL ES 3.00 has no `textureNumLevels`.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> Corner {
    let at = index % 3u;
    let uv = vec2<f32>(f32((at << 1u) & 2u), f32(at & 2u));
    var out: Corner;
    out.clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.uv = uv;
    out.last = i32(index / 3u);
    return out;
}

@fragment
fn fs_main(in: Corner) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture));
    let across = dpdx(in.uv) * size;
    let down = dpdy(in.uv) * size;
    let covered = sqrt(max(dot(across, across), dot(down, down)));
    let level = clamp(log2(max(covered, 1.0e-6)), 0.0, f32(in.last));
    let larger = i32(level);
    return mix(
        premultiplied(in.uv, larger),
        premultiplied(in.uv, min(larger + 1, in.last)),
        fract(level),
    );
}

// Level `level` at `uv`, the four texels round it premultiplied, then
// blended as a linear sampler clamped to the edge would.
fn premultiplied(uv: vec2<f32>, level: i32) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(picture, level));
    let at = uv * vec2<f32>(size) - 0.5;
    let first = vec2<i32>(floor(at));
    let part = at - floor(at);
    let over = mix(texel(first, size, level), texel(first + vec2<i32>(1, 0), size, level), part.x);
    let under = mix(
        texel(first + vec2<i32>(0, 1), size, level),
        texel(first + vec2<i32>(1, 1), size, level),
        part.x,
    );
    return mix(over, under, part.y);
}

fn texel(at: vec2<i32>, size: vec2<i32>, level: i32) -> vec4<f32> {
    let t = textureLoad(picture, clamp(at, vec2<i32>(0), size - 1), level);
    return vec4<f32>(t.rgb * t.a, t.a);
}
