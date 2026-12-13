//! A headless GPU device for a test, and waiting for it to go idle.

use fanalor_render::wgpu;

/// Returns `None` when the machine has no usable adapter, so a CI runner
/// without a GPU skips rather than fails.
pub fn headless_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let _opening = fanalor_render::device_open::opening();
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());

    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()?;

    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("headless-test-device"),
        ..Default::default()
    }))
    .ok()
}

/// Blocks until `device` has finished all its submitted work and run its
/// callbacks.
///
/// For a test's own bare device. The engine polls through
/// `GpuContext::poll`, which `clippy.toml` holds it to because a lost
/// device's poll error panics in wgpu; a test's device is never lost
/// unless the test loses it, and then that panic fails the test.
pub fn wait_idle(device: &wgpu::Device) {
    #[expect(
        clippy::disallowed_methods,
        reason = "a test's bare device; GpuContext::poll needs a GpuContext"
    )]
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("device poll failed");
}
