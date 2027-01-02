// A ground of up to eight layers — grass, earth, rock, … — blended by
// pictures of how much of each there is where. In the material's file:
//
//   "albedo": Layers(Color, [...])   the layers' colours, one to eight
//   "weights": Layers(Data, [...])   one picture for the first four layers, a
//                                    second for the next four: the first layer
//                                    is as much there as the picture is red,
//                                    then green, blue, alpha; drawn once over
//                                    the mesh's texture coordinates 0 to 1
//   "normals": Layers(Data, [...])   the layers' normal maps in the same
//                                    order, or [] for none
//   tiling_0 … tiling_7              how many times each layer repeats over
//                                    what `weights` is drawn once over
//   normal_scale                     how deep the normal maps are
//
// The rest — the roughness, a tint — is the standard block's. A weights
// picture's alpha counts only where there is a layer for it, the fourth or the
// eighth: leave a picture of three opaque, as many a paint program drops the
// colours of a pixel that is wholly transparent.

// Where to read `weights`: kept off the picture's edge by as far as the texels
// read there reach, since the sampler repeats and the far side is not near.
fn weights_at(uv: vec2<f32>, across: vec2<f32>, down: vec2<f32>) -> vec2<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(weights));
    let reach = clamp(max(0.5 * texel, max(abs(across), abs(down))), vec2<f32>(0.0), vec2<f32>(0.5));
    return clamp(uv, reach, 1.0 - reach);
}

fn surface(in: SurfaceInput) -> Surface {
    var s = standard_surface(in);
    // How far the texture coordinate goes from one pixel to the next, taken
    // here where every pixel comes: below, a layer is read only where there is
    // some of it, and what is read with its own gradients may be.
    let across = dpdx(in.uv);
    let down = dpdy(in.uv);

    let at = weights_at(in.uv, across, down);
    let first = textureSampleGrad(weights, surface_sampler, at, 0, across, down);
    var more = vec4<f32>(0.0);
    if weights_layers > 1u {
        more = textureSampleGrad(weights, surface_sampler, at, 1, across, down);
    }
    var amount = array<f32, 8>(first.x, first.y, first.z, first.w, more.x, more.y, more.z, more.w);
    var tiling = array<f32, 8>(
        material.tiling_0, material.tiling_1, material.tiling_2, material.tiling_3,
        material.tiling_4, material.tiling_5, material.tiling_6, material.tiling_7,
    );

    let layers = min(albedo_layers, 4u * weights_layers);
    var color = vec3<f32>(0.0);
    var bent = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0u; i < layers; i += 1u) {
        // Under half a step of a byte there is none of it.
        if amount[i] < 0.5 / 255.0 {
            continue;
        }
        let uv = in.uv * tiling[i];
        let dx = across * tiling[i];
        let dy = down * tiling[i];
        color += amount[i] * textureSampleGrad(albedo, surface_sampler, uv, i32(i), dx, dy).rgb;
        var normal = vec3<f32>(0.0, 0.0, 1.0);
        if i < normals_layers {
            normal = textureSampleGrad(normals, surface_sampler, uv, i32(i), dx, dy).xyz * 2.0 - 1.0;
        }
        bent += amount[i] * normal;
        total += amount[i];
    }
    // Where no layer is, the first.
    if total <= 0.0 {
        color = textureSampleGrad(
            albedo, surface_sampler, in.uv * tiling[0], 0, across * tiling[0], down * tiling[0],
        ).rgb;
        bent = vec3<f32>(0.0, 0.0, 1.0);
        total = 1.0;
    }

    s.base_color *= color / total;
    bent = vec3<f32>(bent.xy * material.normal_scale, bent.z);
    if normals_layers > 0u && dot(in.tangent, in.tangent) > 0.5 {
        s.normal = unit_or(in.tangent * bent.x + in.bitangent * bent.y + in.normal * bent.z, in.normal);
    }
    return s;
}
