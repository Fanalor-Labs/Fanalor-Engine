//! A copy the GPU does not hand back is an error, never a black picture
//! (stage 164): a readback after its device is gone says why it failed.

use std::sync::Arc;

use fanalor_render::{read_rgba8, wgpu, Filter, ReadbackError, RenderTarget};

const SIZE: u32 = 4;

#[test]
fn a_readback_from_a_destroyed_device_is_an_error() {
    let Some((device, queue)) = fanalor_testkit::headless_device() else {
        eprintln!("no adapter: skipping");
        return;
    };
    let target = RenderTarget::new(
        &device,
        "readback",
        wgpu::TextureFormat::Rgba8Unorm,
        SIZE,
        SIZE,
        Filter::Linear,
    );
    let read = read_rgba8(&device, &queue, target.texture(), SIZE, SIZE);
    assert_eq!(
        read.map(|pixels| pixels.len()),
        Ok((SIZE * SIZE * 4) as usize),
        "a live device reads back every byte"
    );

    // A game's device logs an uncaptured error rather than panic
    // (`context/errors.rs`); this one says it, so the readback itself
    // decides what a dead device's copy comes to.
    device.on_uncaptured_error(Arc::new(|error: wgpu::Error| {
        eprintln!("uncaptured, as a game's device would log it: {error}");
    }));
    device.destroy();
    let read = read_rgba8(&device, &queue, target.texture(), SIZE, SIZE);
    eprintln!("after the device was destroyed: {read:?}");
    // Lavapipe (Mesa 25.2.8) refuses the map; a driver may fail the wait
    // instead. Either is an error that says why — never zeros.
    assert!(
        matches!(read, Err(ReadbackError::Map(_) | ReadbackError::Wait(_))),
        "a destroyed device's readback is an error: {read:?}"
    );
}
