// Point and spot lights' shadows, read by the lit surface: which tile of
// the lamps' layer a light casts through, where in it a point falls, and
// how much of the light reaches it. Follows shadow3d.wgsl
// (`shader::SURFACE_3D`), whose map and sampler it reads;
// `render3d::shadow::lamps` is the CPU side. Its names say `3d`, as
// skin3d.wgsl's do: a material's own source shares their scope.

// One tile (`shadow::lamps::uniform`).
struct Lamp3DTile {
    // From the light to the map: xy / w the texture coordinate, z / w the
    // depth, 0 near the light.
    from_light: mat4x4<f32>,
    // The texture coordinates a tap may read: least, then most.
    rect: vec4<f32>,
    // The biases toward the light and along the normal, in metres for each
    // metre from the light along the tile's axis.
    bias: vec4<f32>,
};

struct Lamps3DGpu {
    // x: whether any light has a tile; y: the map's layer they are on.
    params: vec4<u32>,
    // x: half a texel, in texture coordinates.
    texel: vec4<f32>,
    // Each light's first tile, a byte each; 255 for none.
    first: array<vec4<u32>, 8>,
    tiles: array<Lamp3DTile, 16>,
};

// Which of a point light's six tiles looks along `d`: +X, −X, +Y, −Y, +Z,
// −Z (`lamps::tile`'s `FACES`).
fn lamp3d_face(d: vec3<f32>) -> u32 {
    let a = abs(d);
    let y = select(3u, 2u, d.y > 0.0);
    let z = select(5u, 4u, d.z > 0.0);
    let x = select(1u, 0u, d.x > 0.0);
    return select(select(z, y, a.y >= a.z), x, a.x >= a.y && a.x >= a.z);
}

// How much of light `index` reaches a point `to_light` from it, on a
// surface whose geometric normal is `normal`: 1 all of it — and for a
// light with no tile, or past a spot's — 0 none. The point is moved by
// texels of the tile where it is: along the normal, times the sine of its
// angle to the way the tile looks, not to the light — a texel's depths are
// of points side by side on a plane across that axis, so a wall facing the
// light at a tile's edge is as slanted to it as a grazed one — and toward
// the light. Then it is compared at four taps half a texel off, each a
// bilinear blend of four comparisons: a 3 × 3-texel tent. A tap reads at
// level 0, no derivative, so it may follow a branch.
fn lamp3d_shadow(index: u32, light: PunctualGpu, to_light: vec3<f32>, normal: vec3<f32>) -> f32 {
    let word = lights.lamps.first[index >> 4u][(index >> 2u) & 3u];
    let first = (word >> ((index & 3u) * 8u)) & 0xFFu;
    if first >= 16u {
        return 1.0;
    }
    let from_light = -to_light;
    // A point light has no axis: it looks down each of the cube's. Its
    // tile is the one the point is in before it is moved; a tile's margin
    // holds the move.
    let spot = dot(light.spot.xyz, light.spot.xyz) > 0.5;
    let face = lamp3d_face(from_light);
    let cube = vec3<f32>(f32(face < 2u), f32((face & 6u) == 2u), f32(face >= 4u));
    let axis = select(cube, light.spot.xyz, spot);
    let tile = min(first + select(face, 0u, spot), 15u);
    let bias = lights.lamps.tiles[tile].bias.xy * abs(dot(from_light, axis));
    let facing = clamp(dot(normal, axis), -1.0, 1.0);
    let sine = sqrt(1.0 - facing * facing);
    let moved = from_light + normal * (bias.y * sine) + unit_or(to_light, normal) * bias.x;
    let clip = lights.lamps.tiles[tile].from_light * vec4<f32>(moved, 1.0);
    if clip.w <= 0.0 {
        return 1.0;
    }
    let rect = lights.lamps.tiles[tile].rect;
    let uv = clip.xy / clip.w;
    if spot && (any(uv < rect.xy) || any(uv > rect.zw)) {
        return 1.0;
    }
    let depth = clip.z / clip.w;
    let layer = lights.lamps.params.y;
    let h = lights.lamps.texel.x;
    var lit = 0.0;
    for (var i = 0u; i < 4u; i = i + 1u) {
        let side = vec2<f32>(select(-h, h, (i & 1u) == 1u), select(-h, h, i >= 2u));
        let at = clamp(uv + side, rect.xy, rect.zw);
        lit = lit + textureSampleCompareLevel(shadow_map, shadow_sampler, at, layer, depth);
    }
    return lit * 0.25;
}
