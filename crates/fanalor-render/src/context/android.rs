//! Which of Android's two graphics APIs a window is drawn with, decided
//! before there is a surface.

use wgpu::{Backends, InstanceDescriptor};

/// `descriptor` with one backend: Vulkan where it has a device, else
/// OpenGL ES.
///
/// An Android window takes one producer at a time, and `wgpu` makes a
/// surface on every backend its instance has: with both, Vulkan's holds the
/// window and OpenGL's cannot be made (`EGL_BAD_ALLOC`), which is a phone
/// with a Vulkan loader and no Vulkan device left with nothing to draw on.
pub(super) async fn one_backend(mut descriptor: InstanceDescriptor) -> InstanceDescriptor {
    let mut vulkan = InstanceDescriptor::new_without_display_handle_from_env();
    vulkan.backends = descriptor.backends & Backends::VULKAN;
    let devices = wgpu::Instance::new(vulkan)
        .enumerate_adapters(Backends::VULKAN)
        .await;
    descriptor.backends &= if devices.is_empty() {
        log::info!("no Vulkan device here: drawing with OpenGL ES");
        Backends::GL
    } else {
        Backends::VULKAN
    };
    descriptor
}
