//! A copy the GPU does not hand back is an error, never a black picture
//! (stage 164): a readback after its device is gone says why it failed.

use fanalor_render::{read_rgba8, wgpu, Filter, GpuContext, ReadbackError, RenderTarget};

const SIZE: u32 = 4;

#[test]
fn a_readback_from_a_destroyed_device_is_an_error() {
    let Some(gpu) = GpuContext::headless(SIZE, SIZE) else {
        eprintln!("no adapter: skipping");
        return;
    };
    let target = RenderTarget::new(
        gpu.device(),
        "readback",
        wgpu::TextureFormat::Rgba8Unorm,
        SIZE,
        SIZE,
        Filter::Linear,
    );
    let read = read_rgba8(&gpu, target.texture(), SIZE, SIZE);
    assert_eq!(
        read.map(|pixels| pixels.len()),
        Ok((SIZE * SIZE * 4) as usize),
        "a live device reads back every byte"
    );

    gpu.device().destroy();
    // The poll that runs the lost callback. Until then the device is
    // invalid but not known lost, and the readback's buffer would be a
    // validation error, which this strict headless device panics on.
    let _ = gpu.poll(wgpu::PollType::Poll);
    assert!(gpu.is_lost());
    // Nothing is waited for, and the answer says why: never zeros.
    assert_eq!(
        read_rgba8(&gpu, target.texture(), SIZE, SIZE),
        Err(ReadbackError::DeviceLost)
    );
}
