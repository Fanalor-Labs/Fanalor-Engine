//! Surface materials drawn on a lit sphere, and every asset file's
//! thumbnail, for a panel to show.

use fanalor_assets::{AssetPath, SurfaceSource};

use super::UiFrame;
use crate::ui::TextureId;

impl UiFrame<'_> {
    /// `source` drawn on a lit sphere, `size` pixels a side, for a panel
    /// to show — the inspector's live preview of a material being edited
    /// (a material file's thumbnail is [`asset_thumbnail`](Self::asset_thumbnail)).
    ///
    /// `key` names the preview: one asked for under the same key and size
    /// reuses its target, and is drawn again only when `source` or one of
    /// its images changed. The images are loaded as it is drawn. Drawn after
    /// the layout; `None` the first frame a key is asked for — draw a blank
    /// and ask again, as for [`thumbnail`](Self::thumbnail).
    pub fn surface_preview(
        &mut self,
        key: &str,
        size: u32,
        source: &SurfaceSource,
    ) -> Option<TextureId> {
        self.previews.ask(key, size, source)
    }

    /// The thumbnail of the asset file at `path`, for a panel to show —
    /// the asset browser's tile: a scene, a prefab or a model drawn alone
    /// and framed whole, a material on a sphere or a quad, a sky's
    /// panorama, a sound's waveform, "Aa" in a font. `None` until it has a
    /// picture, and always for a file with none (a texture is its own
    /// [`thumbnail`](Self::thumbnail); an animation keeps its badge).
    ///
    /// Made after the layout, 128 pixels a side, and kept in the project's
    /// [`THUMBNAIL_CACHE_DIR`](crate::THUMBNAIL_CACHE_DIR): every picture
    /// the cache holds arrives the frame after it is first asked for; one
    /// it does not is drawn, one a frame, and kept. A file it reads
    /// changing — its own, or any its walk follows — draws it again.
    /// The picture's alpha is premultiplied, as egui draws one.
    pub fn asset_thumbnail(&mut self, path: &AssetPath) -> Option<TextureId> {
        self.asset_thumbnails.ask(path)
    }

    /// How many asset thumbnails were drawn and read from the disk cache,
    /// and when; see [`asset_thumbnail`](Self::asset_thumbnail).
    pub fn thumbnail_stats(&self) -> crate::ThumbnailStats {
        self.asset_thumbnails.stats()
    }
}
