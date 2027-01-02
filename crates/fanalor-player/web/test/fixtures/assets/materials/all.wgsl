// Reads all four of the textures a surface material may name, a picture each or
// layers: with the standard's five, the shadow map, the sky's cube and the BRDF
// table, twelve of the sixteen a fragment stage is guaranteed on WebGL2 and
// WebGPU. All but one have no image and read white, so the sphere glows that
// one's colour. A web-test fixture (scenes/refusals.ron), not a sample.
fn surface(in: SurfaceInput) -> Surface {
    var s = standard_surface(in);
    let others = textureSample(a, surface_sampler, in.uv).rgb
        * textureSample(b, surface_sampler, in.uv).rgb
        * textureSample(c, surface_sampler, in.uv, 0).rgb
        * textureSample(d, surface_sampler, in.uv, 0).rgb;
    s.emissive = others * textureSample(d, surface_sampler, in.uv, 5).rgb;
    return s;
}
