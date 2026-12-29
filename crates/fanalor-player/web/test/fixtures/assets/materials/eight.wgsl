// Reads all eight of the textures a surface material may name: with the
// standard's five, the shadow map, the sky's cube and the BRDF table, the
// sixteen a fragment stage is guaranteed on WebGL2 and WebGPU. Seven have
// no image and read white, so the sphere glows the eighth's colour. A
// web-test fixture (scenes/refusals.ron), not a sample.
fn surface(in: SurfaceInput) -> Surface {
    var s = standard_surface(in);
    let others = textureSample(a, surface_sampler, in.uv).rgb
        * textureSample(b, surface_sampler, in.uv).rgb
        * textureSample(c, surface_sampler, in.uv).rgb
        * textureSample(d, surface_sampler, in.uv).rgb
        * textureSample(e, surface_sampler, in.uv).rgb
        * textureSample(f, surface_sampler, in.uv).rgb
        * textureSample(g, surface_sampler, in.uv).rgb;
    s.emissive = others * textureSample(h, surface_sampler, in.uv).rgb;
    return s;
}
