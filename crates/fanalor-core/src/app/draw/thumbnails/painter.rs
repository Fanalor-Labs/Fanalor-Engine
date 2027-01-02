//! The app as a thumbnail's painter: each kind's generator, the upload
//! of a picture, and the UI's ids for them.

use std::path::PathBuf;

use fanalor_assets::AssetPath;
use fanalor_render::{Filter, Texture};

use super::update::{Painter, Unpainted};
use super::{face, sky, waveform, Kind, Picture, SIZE};
use crate::app::ui_views::UiViews;
use crate::app::App;
use crate::graphics::GraphicsQuality;
use crate::ui::TextureId;

/// The app drawing thumbnails, and the UI they are shown in.
pub(in crate::app) struct AppPainter<'a> {
    /// What draws the GPU kinds and holds the device.
    pub app: &'a mut App,
    /// Where pictures are registered.
    pub views: &'a mut dyn UiViews,
}

impl Painter for AppPainter<'_> {
    fn root(&self) -> PathBuf {
        self.app
            .asset_root
            .clone()
            .unwrap_or_else(fanalor_assets::default_root)
    }

    fn can_show(&mut self) -> bool {
        self.app.renderer.is_some() && self.app.gpu_usable()
    }

    fn draw(&mut self, path: &AssetPath, kind: Kind) -> Result<Vec<u8>, Unpainted> {
        let root = self.root();
        let failed = Unpainted::Failed;
        // Kept on disk as the project's own settings draw it: a game being
        // played at a lower quality would leave a picture of that one there.
        if matches!(kind, Kind::World | Kind::Material)
            && self.app.graphics.quality() != GraphicsQuality::High
        {
            return Err(Unpainted::NotYet);
        }
        match kind {
            Kind::World => self.app.draw_world_thumbnail(path),
            Kind::Material => self.app.draw_material_thumbnail(path),
            Kind::Sky => sky::picture(&root, path).map_err(failed),
            Kind::Sound => waveform::peaks(&root, path)
                .map(|peaks| waveform::picture(&peaks))
                .map_err(failed),
            Kind::Face => face::picture(&root, path).map_err(failed),
        }
    }

    fn show(&mut self, rgba: &[u8]) -> Option<Picture> {
        let renderer = self.app.renderer.as_ref()?;
        let (device, queue) = (renderer.context().device(), renderer.context().queue());
        let texture = Texture::from_rgba8(
            device,
            queue,
            "asset-thumbnail",
            rgba,
            SIZE,
            SIZE,
            Filter::Linear,
        )
        .ok()?;
        let id = self
            .views
            .register_view(device, texture.raw_view(), Filter::Linear);
        Some(Picture {
            _kept: Box::new(texture),
            id,
        })
    }

    fn free(&mut self, id: TextureId) {
        self.views.free_view(id);
    }
}

impl App {
    /// The thumbnails the last layout asked for, made through `views`:
    /// see [`AssetThumbnails::update`](super::AssetThumbnails::update).
    pub(in crate::app) fn update_asset_thumbnails(&mut self, views: &mut dyn UiViews) {
        let mut thumbnails = std::mem::take(&mut self.asset_thumbnails);
        thumbnails.update(&mut AppPainter { app: self, views });
        self.asset_thumbnails = thumbnails;
    }
}
