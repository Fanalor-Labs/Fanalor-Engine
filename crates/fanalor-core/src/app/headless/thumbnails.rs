//! The asset thumbnails in a run with no UI: asked for and made as the
//! editor's frame makes them, shown to no one — for a benchmark, or a
//! tool that reads their counts.

use std::sync::atomic::{AtomicU64, Ordering};

use fanalor_assets::AssetPath;
use fanalor_render::{wgpu, Filter};

use super::Headless;
use crate::app::ui_views::UiViews;
use crate::ui::TextureId;
use crate::ThumbnailStats;

impl Headless {
    /// Asks for the thumbnails of `paths`, as the asset browser's tiles
    /// on screen do during a layout, then makes them as the next frame
    /// does before its layout: each keyed by its files, read from the
    /// disk cache beside the asset root, and at most one not there drawn
    /// and kept. Answers the counts so far. Nothing is drawn before the
    /// device is made (the first [`screenshot`](Self::screenshot)); the
    /// thumbnails of a sound, a sky and a font are drawn on the CPU but
    /// uploaded all the same.
    pub fn thumbnails(&mut self, paths: &[AssetPath]) -> ThumbnailStats {
        for path in paths {
            self.app.asset_thumbnails.ask(path);
        }
        self.app.update_asset_thumbnails(&mut Unseen);
        self.app.asset_thumbnails.stats()
    }
}

/// A UI that is handed thumbnails and shows none: an id each, unique in
/// the process, and nothing kept.
struct Unseen;

impl UiViews for Unseen {
    fn register_view(&mut self, _: &wgpu::Device, _: &wgpu::TextureView, _: Filter) -> TextureId {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        TextureId::User(NEXT.fetch_add(1, Ordering::Relaxed))
    }

    fn update_view(&mut self, _: &wgpu::Device, _: TextureId, _: &wgpu::TextureView, _: Filter) {}

    fn free_view(&mut self, _: TextureId) {}
}
