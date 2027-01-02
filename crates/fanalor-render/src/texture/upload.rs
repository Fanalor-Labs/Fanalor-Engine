//! Putting pixels on the GPU: the upload, and whether an sRGB texture can
//! be viewed as its plain counterpart.

use super::DecodedImage;

/// Whether `device` can view an sRGB texture as its plain counterpart
/// (`DownlevelFlags::VIEW_FORMATS`). wgpu 30's GL backend — WebGL2 among it
/// — never can; every other backend always can. Read off the backend
/// because a `Device` does not report its downlevel flags.
pub fn reinterprets_srgb(device: &wgpu::Device) -> bool {
    device.adapter_info().backend != wgpu::Backend::Gl
}

/// Makes a sampled 2D texture of `format` holding `rgba` and, under it,
/// `levels`, each half the one before; with `view_raw`, one that can also
/// be viewed as `format` without its sRGB suffix.
// A texture's own inputs, each of them named at the call.
#[allow(clippy::too_many_arguments)]
pub(super) fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    format: wgpu::TextureFormat,
    view_raw: bool,
    (width, height): (u32, u32),
    rgba: &[u8],
    levels: &[DecodedImage],
) -> wgpu::Texture {
    let raw = [format.remove_srgb_suffix()];
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: extent(width, height),
        mip_level_count: 1 + levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        // Reinterpreting these pixels as plain `Rgba8Unorm` has to be
        // declared up front; a view format missing from this list is
        // rejected when the view is created, not when it is sampled.
        view_formats: if view_raw { &raw } else { &[] },
    });
    write_layer(queue, &texture, 0, (width, height), rgba, levels);
    texture
}

/// Writes `rgba` and, under it, `levels` into `layer` of `texture`, which is
/// as large and has as many levels.
pub(super) fn write_layer(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    layer: u32,
    (width, height): (u32, u32),
    rgba: &[u8],
    levels: &[DecodedImage],
) {
    let whole = (width, height, rgba);
    let smaller = levels.iter().map(|l| (l.width, l.height, &l.rgba[..]));
    for (level, (width, height, rgba)) in std::iter::once(whole).chain(smaller).enumerate() {
        // `write_texture` has no 256-byte row alignment requirement, unlike
        // `copy_buffer_to_texture`.
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d {
                    z: layer,
                    ..wgpu::Origin3d::ZERO
                },
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
            extent(width, height),
        );
    }
}

fn extent(width: u32, height: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}
