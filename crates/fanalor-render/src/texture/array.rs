//! A material's texture arrays, and how many layers one is asked for.

/// The layers to ask for to hold `layers` of them and have an array on every
/// backend.
///
/// `wgpu-hal`'s GL backend — WebGL2 among it — takes what a texture is from
/// its shape, not from how it is viewed (`gles/mod.rs`,
/// `get_info_from_desc`): one layer is a plain texture, and a square one
/// whose layers are a multiple of six a cube, or an array of cubes. Neither
/// can be seen as an array. One layer more makes it one. It is so on every
/// backend, and for any shape: what a test draws natively is what a browser
/// does.
pub(crate) fn array_layers(layers: u32) -> u32 {
    match layers {
        0 | 1 => 2,
        n if n.is_multiple_of(6) => n + 1,
        n => n,
    }
}

/// Makes the 2D array `texture` describes, with the layers it asks for and
/// one more where GL would take it for something else ([`array_layers`]).
/// What a [`LayeredTexture`](super::LayeredTexture) is made by; the shadow
/// map (`render3d/shadow/`) makes its own and sees to its own count.
pub(crate) fn texture_array(
    device: &wgpu::Device,
    texture: &wgpu::TextureDescriptor<'_>,
) -> wgpu::Texture {
    let size = wgpu::Extent3d {
        depth_or_array_layers: array_layers(texture.size.depth_or_array_layers),
        ..texture.size
    };
    device.create_texture(&wgpu::TextureDescriptor {
        size,
        ..texture.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_count_is_one_gl_takes_for_a_plain_texture_or_a_cube() {
        for layers in 0..=super::super::MAX_TEXTURE_LAYERS {
            let asked = array_layers(layers);
            assert!(asked >= layers && asked <= layers.max(1) + 1, "{layers}");
            assert!(asked > 1 && !asked.is_multiple_of(6), "{layers}: {asked}");
            assert!(asked <= super::super::MAX_TEXTURE_LAYERS, "{layers}");
        }
        assert_eq!([1, 2, 5, 6, 7, 12].map(array_layers), [2, 2, 5, 7, 7, 13]);
    }
}
