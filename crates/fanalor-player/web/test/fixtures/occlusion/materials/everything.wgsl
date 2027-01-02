// Reads all four textures a surface material may name, each of them layers:
// with the standard's five, the shadow map, the sky's cube, the BRDF table,
// the decals' atlas and the ambient occlusion, fourteen of the sixteen a
// fragment stage is guaranteed on WebGL2 and WebGPU. A band of each, from the
// left. A web-test fixture (scenes/occlusion.ron), not a sample.
fn surface(in: SurfaceInput) -> Surface {
    var s = standard_surface(in);
    let first = textureSample(a, surface_sampler, in.uv, 1).rgb;
    let second = textureSample(b, surface_sampler, in.uv, 1).rgb;
    let third = textureSample(c, surface_sampler, in.uv, 1).rgb;
    let fourth = textureSample(d, surface_sampler, in.uv, 1).rgb;
    let left = select(second, first, in.uv.x < 0.25);
    let right = select(fourth, third, in.uv.x < 0.75);
    s.base_color *= select(right, left, in.uv.x < 0.5);
    return s;
}
