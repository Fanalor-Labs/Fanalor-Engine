//! Making the device: for a window, awaited or blocked on, and headless.

use wgpu::SurfaceTarget;

use super::adapter::{optional_features, present_mode, required_limits, srgb_format};
use super::{errors, lost, GpuContext, TargetSupport};
use crate::frame_buffers::FrameBuffers;

impl GpuContext {
    /// `target` is anything `wgpu` can build a surface from — typically an
    /// `Arc<winit::window::Window>`. Blocks on adapter/device acquisition,
    /// which happens once at startup.
    ///
    /// Native only: a browser cannot block, so the web builds its context
    /// through [`GpuContext::new_async`].
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(target: impl Into<SurfaceTarget<'static>>, width: u32, height: u32) -> Self {
        let _opening = crate::device_open::opening();
        pollster::block_on(Self::new_async(target, width, height))
    }

    /// [`GpuContext::new`], awaited rather than blocked on: what a browser
    /// requires, where the adapter and device arrive through promises.
    ///
    /// On the web, WebGPU where the browser has it and WebGL2 where it does
    /// not — decided before the instance exists, since wgpu cannot fall back
    /// afterwards.
    pub async fn new_async(
        target: impl Into<SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Self {
        // `_from_env` honours WGPU_BACKEND / WGPU_POWER_PREF for debugging.
        let descriptor = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        #[cfg(target_arch = "wasm32")]
        let instance = wgpu::util::new_instance_with_webgpu_detection(descriptor).await;
        #[cfg(not(target_arch = "wasm32"))]
        let instance = wgpu::Instance::new(descriptor);

        let surface = instance
            .create_surface(target)
            .expect("failed to create surface");

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .expect("no compatible GPU adapter found");

        log::info!("adapter: {:?}", adapter.get_info());

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("fanalor-device"),
                required_features: optional_features(&adapter),
                required_limits: required_limits(&adapter),
                ..Default::default()
            })
            .await
            .expect("failed to request device");
        let lost = lost::Lost::install(&device);
        let errors = errors::UncapturedErrors::install(&device, false, &lost);

        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .expect("surface not supported by adapter");
        let format = srgb_format(&surface.get_capabilities(&adapter).formats, &mut config);
        // Said rather than left to the default config, which takes the
        // first mode the adapter lists: vsync on, the one mode every
        // surface has, so `vsync()` is true from the first frame.
        config.present_mode = present_mode(true);
        surface.configure(&device, &config);
        let downlevel = adapter.get_downlevel_capabilities().flags;
        let targets = TargetSupport::of(&adapter, device.features(), format);

        Self {
            surface: Some(surface),
            device,
            queue,
            config,
            format,
            downlevel,
            frame_buffers: FrameBuffers::default(),
            targets,
            errors,
            lost,
        }
    }

    /// A device with no window, for drawing offscreen: a test, a screenshot,
    /// a headless run. `None` when the machine has no usable adapter — the
    /// caller's cue to go without pictures rather than fail.
    ///
    /// The format is the sRGB one a window most often gets, so a frame drawn
    /// here matches a window's.
    pub fn headless(width: u32, height: u32) -> Option<Self> {
        let opening = crate::device_open::opening();
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .ok()?;
        log::info!("headless adapter: {:?}", adapter.get_info());
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("fanalor-headless-device"),
            required_features: optional_features(&adapter),
            ..Default::default()
        }))
        .ok()?;
        drop(opening);
        let lost = lost::Lost::install(&device);
        let errors = errors::UncapturedErrors::install(&device, cfg!(debug_assertions), &lost);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: wgpu::TextureFormat::Bgra8UnormSrgb,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: Vec::new(),
        };
        let downlevel = adapter.get_downlevel_capabilities().flags;
        let targets = TargetSupport::of(&adapter, device.features(), config.format);
        Some(Self {
            surface: None,
            device,
            queue,
            format: config.format,
            config,
            downlevel,
            frame_buffers: FrameBuffers::default(),
            targets,
            errors,
            lost,
        })
    }
}
