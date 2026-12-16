//! Copying a rendered texture back to the CPU, and why a copy can fail.

use std::fmt;
use std::time::Duration;

use crate::{GpuContext, PollError};

/// How long the map's answer is waited for once the GPU's wait is over:
/// far longer than a callback another thread is running takes, short
/// enough that a lost answer fails a frame rather than hangs it.
const MAP_ANSWER: Duration = Duration::from_secs(5);

/// Why [`read_rgba8`] has no pixels to give: the GPU never handed the copy
/// back, and a caller says so rather than showing a black picture.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it outside
/// this crate keeps a `_` arm. One naming every variant does not compile (stage
/// 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_render::ReadbackError as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::DeviceLost | E::Wait(..) | E::Map(..) | E::NotMapped => 0,
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReadbackError {
    /// The device is lost: the copy was never waited for
    /// ([`GpuContext::poll`]).
    DeviceLost,
    /// Waiting for the GPU to finish the copy failed; the reason as `wgpu`
    /// gave it.
    Wait(String),
    /// The buffer the copy landed in would not map for reading; the reason
    /// as `wgpu` gave it.
    Map(String),
    /// The buffer's map was neither done nor refused within a few seconds
    /// of the GPU's wait ending.
    NotMapped,
}

impl fmt::Display for ReadbackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceLost => write!(f, "the GPU device was lost"),
            Self::Wait(e) => write!(f, "waiting for the GPU's copy failed: {e}"),
            Self::Map(e) => write!(f, "the copy's buffer would not map: {e}"),
            Self::NotMapped => write!(f, "the GPU's copy was never handed back"),
        }
    }
}

impl std::error::Error for ReadbackError {}

/// The pixels of `texture`, `width` by `height`, as tightly packed RGBA
/// bytes, top row first.
///
/// For a texture of four bytes per pixel carrying `COPY_SRC` — every
/// [`RenderTarget`](crate::RenderTarget) does. A BGRA texture's channels
/// are swapped into RGBA order; the bytes are otherwise as stored, so an
/// sRGB target reads back as the sRGB values a screen would show. Blocks
/// until the copy is done.
///
/// A copy the GPU does not hand back — a lost device, a buffer that will
/// not map — is a [`ReadbackError`], never a picture of zeros.
pub fn read_rgba8(
    gpu: &GpuContext,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, ReadbackError> {
    let (device, queue) = (gpu.device(), gpu.queue());
    // Rows of a copy are padded to 256 bytes; the padding is stepped over.
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded = (width * 4).div_ceil(align) * align;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(padded) * u64::from(height),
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
            buffer: &buffer,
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

    let (sent, mapped) = std::sync::mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |result| {
        let _ = sent.send(result);
    });
    gpu.poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| match e {
            PollError::DeviceLost => ReadbackError::DeviceLost,
            PollError::Wait(e) => ReadbackError::Wait(e.to_string()),
        })?;
    // Another thread polling the same device can take the map's callback
    // off the queue during our wait and run it a moment after the wait
    // returns, so the answer is waited for, briefly — never forever: a
    // callback that never runs is `NotMapped`, not a hang.
    match mapped.recv_timeout(MAP_ANSWER) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => return Err(ReadbackError::Map(e.to_string())),
        Err(_) => return Err(ReadbackError::NotMapped),
    }

    let bgra = matches!(
        texture.format(),
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
    );
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    {
        let view = buffer
            .get_mapped_range(..)
            .map_err(|e| ReadbackError::Map(e.to_string()))?;
        for y in 0..height {
            let row = &view[(y * padded) as usize..][..(width * 4) as usize];
            for pixel in row.as_chunks::<4>().0 {
                if bgra {
                    out.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
                } else {
                    out.extend_from_slice(pixel);
                }
            }
        }
    }
    buffer.unmap();
    Ok(out)
}
