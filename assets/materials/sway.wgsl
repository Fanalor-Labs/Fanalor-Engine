// Sways in the wind: trees, grass, banners. Each vertex is pushed along
// `wind` (x and z) and back by a sine of the time, as far as `bend` metres
// for each metre it stands above its entity's origin — the foot still, the
// top swinging — and each entity is out of step with its neighbours by
// where it stands. Never further than `vertex_offset_max`, which the engine
// also grows the mesh's bounds by, so it is not culled while swung out of
// them. Shaded as the standard surface is.
fn surface(in: SurfaceInput) -> Surface {
    return standard_surface(in);
}

fn vertex_offset(in: VertexInput) -> vec3<f32> {
    let height = max(in.world.y - in.origin.y, 0.0);
    let phase = in.time * material.speed + dot(in.origin.xz, vec2<f32>(0.37, 0.61));
    let reach = material.vertex_offset_max;
    let sway = clamp(sin(phase) * material.bend * height, -reach, reach);
    let toward = unit_or(vec3<f32>(material.wind.x, 0.0, material.wind.y), vec3<f32>(1.0, 0.0, 0.0));
    return toward * sway;
}
