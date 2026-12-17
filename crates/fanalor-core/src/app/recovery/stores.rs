//! Every store holding GPU objects, rebuilt against a renderer made again:
//! what `recovery.rs` does once the new device is in place.
//!
//! The renderer's own state (pipelines, passes, targets, the 3D world's
//! shadow maps and sky light) was made fresh with it. Here: the textures,
//! each under its handle (`Textures::recreate`); the world's GPU particles
//! and skinned meshes, the material pipelines and the cameras' targets,
//! which are made again on first use; the scene's targets; the UI layer
//! and every view it was handed; the 3D world's caches and its models'
//! images. A GPU emitter's particles start over — their state lived only
//! on the lost device.

use fanalor_assets::ImageSink;
use fanalor_jobs::JobPool;
use fanalor_render::{Filter, RenderTarget};

use super::super::ui_views::UiViews;
use super::super::App;

impl App {
    /// Rebuilds every GPU store against the renderer in place, the UI's
    /// layer with them.
    pub(super) fn rebuild_gpu_stores(&mut self) {
        let mut egui = self.egui.take();
        if let (Some(egui), Some(renderer)) = (egui.as_mut(), self.renderer.as_ref()) {
            let context = renderer.context();
            egui.recreate(context.device(), context.queue(), context.format());
        }
        self.rebuild_gpu_stores_for(egui.as_mut().map(|egui| egui as &mut dyn UiViews));
        self.egui = egui;
    }

    /// Rebuilds every GPU store against the renderer in place, then points
    /// `ui`'s ids at the new views — the viewport's, every thumbnail's —
    /// after the models' images are provided again, so a thumbnail of one
    /// shows its picture, not the checker it was until then.
    pub(in crate::app) fn rebuild_gpu_stores_for(&mut self, ui: Option<&mut dyn UiViews>) {
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        if let Some(window) = self.window.as_ref() {
            // As at startup: the window may have changed size meanwhile.
            let size = window.inner_size();
            renderer.resize(size.width, size.height);
            // The resize shapes the camera for the window; the editor's
            // scene is projected for its panel's target, which keeps its
            // size (draw.rs sets it only when that target resizes).
            if let Some(target) = self.scene_target.as_ref() {
                renderer.camera.aspect = target.aspect();
            }
        }
        let device = renderer.context().device().clone();
        let queue = renderer.context().queue().clone();
        let format = renderer.context().format();
        let layout = renderer.texture_layout().clone();

        if let Some(textures) = self.textures.as_mut() {
            textures.set_target_format(format);
            let jobs = JobPool::with_available_parallelism();
            textures.recreate(&device, &queue, &layout, &jobs);
        }

        // Made again on first use.
        self.material_bank = None;
        self.camera_pool.clear();
        self.batch_buffers = Default::default();
        self.gpu_rings = Default::default();
        self.skinned_meshes = Default::default();
        self.side_worlds.forget_gpu();

        let remake = |target: Option<RenderTarget>, label: &str| {
            target.map(|old| {
                RenderTarget::new(
                    &device,
                    label,
                    format,
                    old.width(),
                    old.height(),
                    Filter::Linear,
                )
            })
        };
        self.scene_target = remake(self.scene_target.take(), "scene-viewport");
        self.post_target = remake(self.post_target.take(), "scene-viewport-graded");

        let images = self.textures.as_mut().map(|textures| ImageSink {
            textures,
            device: &device,
            queue: &queue,
        });
        self.world3d.recreate(self.materials.as_mut(), images);

        // After the models' images are provided again: a thumbnail of one
        // points at its picture, not the checker it was until then. The
        // asset thumbnails are read from their disk cache again.
        let Some(ui) = ui else {
            self.asset_thumbnails.forget_gpu(&mut |_| {});
            return;
        };
        if let (Some(id), Some(graded)) = (self.viewport, self.post_target.as_ref()) {
            ui.update_view(&device, id, graded.raw_view(), Filter::Linear);
        }
        if let Some(textures) = self.textures.as_ref() {
            self.thumbnails.repoint(&mut *ui, &device, textures);
        }
        self.asset_thumbnails.forget_gpu(&mut |id| ui.free_view(id));
    }
}
