//! A texture read again from its file, under the handle it already has.

use fanalor_render::texture::TextureUse;
use fanalor_render::wgpu::{Device, Queue};

use super::{is_render_texture, Textures};
use crate::path::AssetPath;

impl Textures {
    /// Re-reads `path` and swaps the new pixels in under the handle it already
    /// has. Returns whether anything changed.
    ///
    /// The handle is deliberately stable: every sprite in the world stores the
    /// one it was given, and the scene file stores the path. Issuing a new
    /// handle would mean walking the world to repoint them, and would make the
    /// scene dirty for a change nobody made to it.
    ///
    /// A path that was never loaded is ignored. The watch is on the whole asset
    /// root, so most events name files no scene has asked for; loading them
    /// here would upload every PNG in the project the first time one of them
    /// was touched.
    ///
    /// A texture it is a layer of takes it too
    /// ([`reload_layers`](Self::reload_layers)).
    pub fn reload(&mut self, device: &Device, queue: &Queue, path: &AssetPath) -> bool {
        let layers = self.reload_layers(device, queue, path);
        self.reload_picture(device, queue, path) || layers
    }

    fn reload_picture(&mut self, device: &Device, queue: &Queue, path: &AssetPath) -> bool {
        let Some(&handle) = self.by_path.get(path) else {
            return false;
        };
        if is_render_texture(path.as_str()) {
            return self.reload_render_texture(device, handle, path);
        }

        // The levels it had: what draws it wants the same of the new pixels.
        let uses: Vec<TextureUse> = self.get(handle).level_uses().collect();
        let texture = match self.read(device, queue, path, &uses) {
            Ok(texture) => texture,
            Err(e) => {
                // The previous pixels stay on screen. An image editor's save
                // leaves the file truncated for a few milliseconds and the
                // debounce window does not always cover it, so degrading to the
                // checker here would flash magenta on every save.
                log::warn!("{e}; keeping the previously loaded texture");
                return false;
            }
        };

        self.swap(device, handle, texture);

        log::info!("reloaded {}", path.as_str());
        true
    }
}
