// A tile of the lamps' shadow layer cleared to the far face
// (`shadow::lamps::clear`): a triangle over its viewport at depth 1, no
// fragment stage, drawn whatever the depth there.

@vertex
fn vs_clear(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    // (−1, −1), (3, −1), (−1, 3): the viewport and beyond.
    let xy = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    return vec4<f32>(xy, 1.0, 1.0);
}
