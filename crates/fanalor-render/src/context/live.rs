//! How many of each GPU resource are alive, for a test to find what is
//! never let go of.

use super::GpuContext;

/// How many of each resource the program holds on a device: those whose
/// last handle was not dropped. A frame that leaves more of one than the
/// frame before drew with leaks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct LiveResources {
    /// Buffers.
    pub buffers: usize,
    /// Textures, a frame's targets among them.
    pub textures: usize,
    /// Views of textures.
    pub texture_views: usize,
    /// Samplers.
    pub samplers: usize,
    /// Bind groups.
    pub bind_groups: usize,
    /// Bind group layouts.
    pub bind_group_layouts: usize,
    /// Pipeline layouts.
    pub pipeline_layouts: usize,
    /// Render pipelines.
    pub render_pipelines: usize,
    /// Compute pipelines.
    pub compute_pipelines: usize,
    /// Shader modules.
    pub shader_modules: usize,
}

impl GpuContext {
    /// What the program holds on this device now; `None` where `wgpu` does
    /// not count it. Not in a browser, which does not say.
    pub fn live_resources(&self) -> Option<LiveResources> {
        let report = self.instance.generate_report()?;
        let hub = report.hub_report();
        Some(LiveResources {
            buffers: hub.buffers.num_kept_from_user,
            textures: hub.textures.num_kept_from_user,
            texture_views: hub.texture_views.num_kept_from_user,
            samplers: hub.samplers.num_kept_from_user,
            bind_groups: hub.bind_groups.num_kept_from_user,
            bind_group_layouts: hub.bind_group_layouts.num_kept_from_user,
            pipeline_layouts: hub.pipeline_layouts.num_kept_from_user,
            render_pipelines: hub.render_pipelines.num_kept_from_user,
            compute_pipelines: hub.compute_pipelines.num_kept_from_user,
            shader_modules: hub.shader_modules.num_kept_from_user,
        })
    }
}
