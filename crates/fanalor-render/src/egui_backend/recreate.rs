//! The backend made again on a new device, after the old one was lost.

use super::EguiBackend;

impl EguiBackend {
    /// Makes the backend again on `device`, drawing into `format`: its
    /// pipeline, buffers and samplers, and every texture egui itself sent
    /// (the font atlas), uploaded again from the CPU copy kept of it. egui
    /// sends a texture whole only once, so without that copy every glyph
    /// would be gone.
    ///
    /// The ids [`register_view`](Self::register_view) gave stay reserved
    /// but draw nothing until their owner points them at a view on the new
    /// device with [`update_view`](Self::update_view): the views they named
    /// belonged to the old one.
    pub fn recreate(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) {
        let whole = self.mirror.whole();
        let next_user_id = self.next_user_id;
        let pending_free = std::mem::take(&mut self.pending_free);
        *self = Self::new(device, format);
        self.next_user_id = next_user_id;
        self.pending_free = pending_free;
        for (id, delta) in &whole {
            self.set_texture(device, queue, *id, delta);
        }
        log::info!(
            "UI backend made again: {} of egui's textures re-sent",
            whole.len()
        );
    }
}
