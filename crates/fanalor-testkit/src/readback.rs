//! A texture's or a buffer's contents copied back to the CPU.

use fanalor_render::wgpu;

use crate::{wait_idle, Rgba};

/// Copies a rendered texture back to the CPU, row by row.
///
/// The texture must carry [`wgpu::TextureUsages::COPY_SRC`] and hold four bytes
/// per pixel.
pub fn read_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Vec<Rgba> {
    // `copy_texture_to_buffer` demands bytes_per_row be a multiple of 256, so
    // every row but the last carries padding the CPU side has to step over.
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded = (width * 4).div_ceil(align) * align;

    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("headless-readback"),
        size: (padded * height) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("readback-encoder"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));

    readback.map_async(wgpu::MapMode::Read, .., |result| {
        result.expect("readback buffer failed to map");
    });
    wait_idle(device);

    let pixels = {
        let mapped = readback
            .get_mapped_range(..)
            .expect("readback buffer range not mapped");
        let mut out = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            let row = (y * padded) as usize;
            for x in 0..width {
                let i = row + (x * 4) as usize;
                out.push(Rgba {
                    r: mapped[i],
                    g: mapped[i + 1],
                    b: mapped[i + 2],
                    a: mapped[i + 3],
                });
            }
        }
        out
    };
    readback.unmap();

    pixels
}

/// Copies the first `size` bytes of a GPU buffer back to the CPU.
///
/// The buffer must carry [`wgpu::BufferUsages::COPY_SRC`]; `size` must be a
/// multiple of four, as every copy between buffers is.
pub fn read_buffer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    size: u64,
) -> Vec<u8> {
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("headless-buffer-readback"),
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("buffer-readback-encoder"),
    });
    encoder.copy_buffer_to_buffer(buffer, 0, &readback, 0, size);
    queue.submit(Some(encoder.finish()));

    readback.map_async(wgpu::MapMode::Read, .., |result| {
        result.expect("readback buffer failed to map");
    });
    wait_idle(device);
    let bytes = readback
        .get_mapped_range(..)
        .expect("readback buffer range not mapped")
        .to_vec();
    readback.unmap();
    bytes
}
