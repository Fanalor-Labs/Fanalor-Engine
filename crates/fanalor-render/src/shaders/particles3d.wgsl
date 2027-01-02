// An emitter's particles in the 3D pass: one quad an instance, its axes
// placed on the CPU (`render3d::particles::ParticleInstance3D`). Follows
// frame3d.wgsl, environment3d.wgsl and occlusion3d.wgsl (`shader::PARTICLES_3D`).

// Lit by the sun and the ambient; a soft dot in place of the texture.
const LIT: u32 = 1u;
const ROUND: u32 = 2u;

@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var picture_sampler: sampler;

// The directional lights and the ambient, as nine coefficients the cosine
// lobe and basis constants are folded into (`particles::light`).
struct ParticleLight {
    sh: array<vec4<f32>, 9>,
};

@group(2) @binding(0) var<uniform> light: ParticleLight;

// The opaque surfaces' depth, read through a nearest sampler: a
// `textureLoad` of one is 0 on WebGL2. White, and not read, without one.
@group(3) @binding(0) var scene_depth: texture_2d<f32>;
@group(3) @binding(1) var depth_sampler: sampler;

struct ParticleIn {
    @location(0) position: vec3<f32>,
    @location(1) right: vec3<f32>,
    @location(2) up: vec3<f32>,
    @location(3) flags: u32,
    @location(4) color: vec4<f32>,
    // left, top, right, bottom.
    @location(5) uv: vec4<f32>,
};

struct ParticleOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // From the middle: 1 at the right edge, 1 at the top.
    @location(1) corner: vec2<f32>,
    @location(2) uv: vec2<f32>,
    // Already lit.
    @location(3) color: vec4<f32>,
    // 1 for the dot, 0 for the picture.
    @location(4) round: f32,
    // Over how many metres before an opaque surface it fades; 0, none.
    @location(5) @interpolate(flat, either) soft: f32,
};

// The light toward `n`: irradiance over π. `SkyIrradiance::at` on the CPU.
fn light_toward(n: vec3<f32>) -> vec3<f32> {
    let e = light.sh[0].rgb
        + light.sh[1].rgb * n.y + light.sh[2].rgb * n.z + light.sh[3].rgb * n.x
        + light.sh[4].rgb * (n.x * n.y) + light.sh[5].rgb * (n.y * n.z)
        + light.sh[6].rgb * (3.0 * n.z * n.z - 1.0)
        + light.sh[7].rgb * (n.x * n.z) + light.sh[8].rgb * (n.x * n.x - n.y * n.y);
    return max(e, vec3<f32>(0.0));
}

// `v` made unit length, 0 where it has none.
fn unit(v: vec3<f32>) -> vec3<f32> {
    return v * inverseSqrt(max(dot(v, v), 1.0e-30));
}

// A corner's normal: the quad's own, turned to the side seen, tilted out
// to the corner, so the picture is lit across as a ball is — one side
// toward the sun, the other away — rather than as a flat card.
fn ball_normal(particle: ParticleIn, corner: vec2<f32>) -> vec3<f32> {
    let right = unit(particle.right);
    let up = unit(particle.up);
    let flat_normal = unit(cross(right, up));
    let to_eye = select(-frame.forward.xyz, frame.eye.xyz - particle.position, frame.eye.w > 0.5);
    let seen = flat_normal * select(-1.0, 1.0, dot(flat_normal, to_eye) >= 0.0);
    return unit(seen + right * corner.x + up * corner.y);
}

@vertex
fn vs_particle(particle: ParticleIn, @builtin(vertex_index) index: u32) -> ParticleOut {
    // Two triangles over the corners: compared, not looked up, so no
    // backend indexes a constant array at run time (quad.wgsl).
    let s = f32(index == 2u || index == 4u || index == 5u);
    let t = f32(index == 1u || index == 2u || index == 4u);
    let corner = vec2<f32>(s * 2.0 - 1.0, 1.0 - t * 2.0);
    let world = particle.position + particle.right * corner.x + particle.up * corner.y;
    let lit = (particle.flags & LIT) != 0u;
    let light_here = select(vec3<f32>(1.0), light_toward(ball_normal(particle, corner)), lit);

    var out: ParticleOut;
    out.clip = frame.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.corner = corner;
    out.uv = mix(particle.uv.xy, particle.uv.zw, vec2<f32>(s, t));
    out.color = vec4<f32>(particle.color.rgb * light_here, particle.color.a);
    out.round = f32((particle.flags & ROUND) != 0u);
    out.soft = f32(particle.flags >> 16u) / 1024.0;
    return out;
}

// How much of a particle is left at a pixel: all of it, but for a soft one
// within reach of what is opaque behind it — the sky is not. Nothing is read
// for a hard one, nor where there is no depth: an explicit level may be, past
// a branch.
fn particle_left(at: vec4<f32>, soft: f32) -> f32 {
    if soft <= 0.0 || occlusion3d_view.params.w < 0.5 {
        return 1.0;
    }
    let uv = at.xy / vec2<f32>(textureDimensions(scene_depth));
    let behind = textureSampleLevel(scene_depth, depth_sampler, uv, 0.0).r;
    if behind <= 0.0 {
        return 1.0;
    }
    return clamp((occlusion3d_metres(behind) - occlusion3d_metres(at.z)) / soft, 0.0, 1.0);
}

// The particle's colour and coverage at a pixel, before the fog.
fn particle_color(in: ParticleOut) -> vec4<f32> {
    let texel = textureSample(picture, picture_sampler, in.uv);
    // (1 − d²)²: full in the middle, level with nothing at the edge.
    let inside = max(1.0 - dot(in.corner, in.corner), 0.0);
    let shown = mix(texel, vec4<f32>(1.0, 1.0, 1.0, inside * inside), in.round);
    let color = shown * in.color;
    return vec4<f32>(clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(MAX_LIGHT)), clamp(color.a, 0.0, 1.0) * particle_left(in.clip, in.soft));
}

// Covers what is behind, fogged as a surface is; premultiplied.
@fragment
fn fs_alpha(in: ParticleOut) -> @location(0) vec4<f32> {
    let color = particle_color(in);
    return vec4<f32>(apply_fog(color.rgb, in.world) * color.a, color.a);
}

// Adds its light to what is behind (blended one to one): fog takes from it
// and gives nothing, as the fog's own light is already there. Its alpha is
// how much of a transparent picture it fills, the brightest channel:
// without it, a flame over nothing in an overlay would be left out.
@fragment
fn fs_additive(in: ParticleOut) -> @location(0) vec4<f32> {
    let color = particle_color(in);
    let given = color.rgb * (color.a * (1.0 - fog_amount(in.world)));
    return vec4<f32>(given, clamp(max(given.r, max(given.g, given.b)), 0.0, 1.0));
}
