// As many bands across as its texture has layers, each that layer's colour. A
// web-test fixture (scenes/layers3d.ron), not a sample.
fn surface(in: SurfaceInput) -> Surface {
    var s = standard_surface(in);
    let band = min(u32(in.uv.x * f32(own_layers)), own_layers - 1u);
    s.base_color = textureSampleGrad(own, surface_sampler, in.uv, band, dpdx(in.uv), dpdy(in.uv)).rgb;
    return s;
}
