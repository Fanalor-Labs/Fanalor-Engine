//! What hands the UI a texture to draw by: egui's layer in a window, a
//! recorder in a test — so what points the UI at a view (thumbnails, a
//! device made again) is driven and checked without a window.

use fanalor_render::{wgpu, Filter};

use crate::ui::{EguiLayer, TextureId};

/// The UI's ids for texture views the engine owns.
pub(in crate::app) trait UiViews {
    /// A new id drawing `view`.
    fn register_view(
        &mut self,
        device: &wgpu::Device,
        view: &wgpu::TextureView,
        filter: Filter,
    ) -> TextureId;

    /// Points `id` at `view`.
    fn update_view(
        &mut self,
        device: &wgpu::Device,
        id: TextureId,
        view: &wgpu::TextureView,
        filter: Filter,
    );

    /// Lets go of `id`.
    fn free_view(&mut self, id: TextureId);
}

impl UiViews for EguiLayer {
    fn register_view(
        &mut self,
        device: &wgpu::Device,
        view: &wgpu::TextureView,
        filter: Filter,
    ) -> TextureId {
        EguiLayer::register_view(self, device, view, filter)
    }

    fn update_view(
        &mut self,
        device: &wgpu::Device,
        id: TextureId,
        view: &wgpu::TextureView,
        filter: Filter,
    ) {
        EguiLayer::update_view(self, device, id, view, filter);
    }

    fn free_view(&mut self, id: TextureId) {
        EguiLayer::free_view(self, id);
    }
}

/// The views a test's UI was handed, by id: what each id draws now.
#[cfg(test)]
#[derive(Debug, Default)]
pub(in crate::app) struct RecordedViews {
    pub views: std::collections::HashMap<TextureId, wgpu::TextureView>,
    next: u64,
}

#[cfg(test)]
impl UiViews for RecordedViews {
    fn register_view(
        &mut self,
        _: &wgpu::Device,
        view: &wgpu::TextureView,
        _: Filter,
    ) -> TextureId {
        self.next += 1;
        let id = TextureId::User(self.next);
        self.views.insert(id, view.clone());
        id
    }

    fn update_view(
        &mut self,
        _: &wgpu::Device,
        id: TextureId,
        view: &wgpu::TextureView,
        _: Filter,
    ) {
        self.views.insert(id, view.clone());
    }

    fn free_view(&mut self, id: TextureId) {
        self.views.remove(&id);
    }
}
