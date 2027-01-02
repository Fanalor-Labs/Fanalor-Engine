//! Every texture made again on a new device, under the handle it already
//! has: what a lost GPU device leaves to rebuild.
//!
//! Handles are kept because everything holds them — sprites, tile layers,
//! a game's own fields — and the scene file holds only the path: new
//! handles would mean walking every holder. So each slot is filled again
//! from its source: a file is read again, a render texture made again from
//! its file, a generated texture (a glyph atlas) from the copy of its
//! pixels kept since it was made, an engine-made target (a UI panel's) at
//! its size and empty for its owner to draw, the checker as the checker. An image a
//! model provided has no file of its own: it holds the checker, marked
//! broken, until the model is imported again and provides it
//! ([`provide`](Textures::provide) swaps under the same handle).
//!
//! A texture with layers has no handle: it is let go, and made again by the
//! next frame that draws it.

use fanalor_jobs::JobPool;
use fanalor_render::texture::TextureUse;
use fanalor_render::wgpu::{BindGroupLayout, Device, Queue};
use fanalor_render::{Filter, Texture};

use super::{decode_picture, is_render_texture, placeholder_texture, Picture, Textures};
use crate::error::AssetError;
use crate::handle::Handle;
use crate::path::AssetPath;

/// A file to read again: its path, its handle, and the levels it had; once
/// decoded, its pixels and those.
struct FileSlot {
    path: AssetPath,
    handle: Handle<Texture>,
    uses: Vec<TextureUse>,
    picture: Option<Result<Picture, AssetError>>,
}

/// The pixels a generated texture was last given, kept for
/// [`Textures::recreate`]: nothing on disk stands behind them.
#[derive(Debug, Clone)]
pub(super) struct Generated {
    pub label: String,
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl Generated {
    fn upload(&self, device: &Device, queue: &Queue) -> Result<Texture, String> {
        Texture::from_rgba8(
            device,
            queue,
            &self.label,
            &self.rgba,
            self.width,
            self.height,
            Filter::Linear,
        )
        .map_err(|e| e.to_string())
    }
}

impl Textures {
    /// Makes every texture again on `device`, each under the handle it
    /// already has, its bind groups made against `layout` — the new
    /// renderer's texture layout. Files are decoded across `jobs`. Returns
    /// how many slots hold the checker for want of their source (a file
    /// that no longer reads, a model's image until it is provided again).
    ///
    /// For a renderer made again after its device was lost: nothing the old
    /// device made is used, so the old textures are let go.
    pub fn recreate(
        &mut self,
        device: &Device,
        queue: &Queue,
        layout: &BindGroupLayout,
        jobs: &JobPool,
    ) -> usize {
        self.layout = layout.clone();
        // Nothing holds one but by its files: made again where it is drawn.
        self.layers.clear();
        let handles: Vec<Handle<Texture>> = self.bind_groups.keys().copied().collect();
        let mut files: Vec<FileSlot> = Vec::new();
        let mut render_textures = Vec::new();
        let mut checkers = 0;
        // A handle a path names: a file, a render texture, or a model's image.
        let mut named = std::collections::HashSet::new();
        for (path, &handle) in &self.by_path {
            named.insert(handle);
            if self.provided.contains_key(&handle) {
                continue;
            }
            if is_render_texture(path.as_str()) {
                render_textures.push((path.clone(), handle));
            } else {
                let uses = self.store.get(handle).map(|t| t.level_uses().collect());
                files.push(FileSlot {
                    path: path.clone(),
                    handle,
                    uses: uses.unwrap_or_default(),
                    picture: None,
                });
            }
        }
        let root = self.root.clone();
        jobs.for_each_chunk_mut(&mut files, 1, |_, chunk| {
            for slot in chunk {
                slot.picture = Some(decode_picture(&root, &slot.path, &slot.uses));
            }
        });
        for FileSlot {
            path,
            handle,
            picture,
            ..
        } in files
        {
            let texture = picture
                .expect("every slot is decoded before the scope returns")
                .and_then(|picture| self.upload(device, queue, &path, &picture));
            match texture {
                Ok(texture) => self.swap(device, handle, texture),
                Err(e) => {
                    log::warn!("{e}; drawing the missing-texture checker instead");
                    self.checker(device, queue, handle);
                    checkers += 1;
                }
            }
        }
        for (path, handle) in render_textures {
            match self.read_render_texture(device, &path) {
                Ok((targets, texture)) => {
                    self.swap(device, handle, texture);
                    self.targets.insert(handle, targets);
                }
                Err(e) => {
                    log::warn!("{e}; drawing the missing-texture checker instead");
                    self.targets.remove(&handle);
                    self.checker(device, queue, handle);
                    checkers += 1;
                }
            }
        }
        for handle in handles {
            if named.contains(&handle) && !self.provided.contains_key(&handle) {
                continue;
            }
            if self.made_targets.contains_key(&handle) {
                continue;
            }
            if self.provided.contains_key(&handle) {
                // Until its model provides it again.
                self.checker(device, queue, handle);
                checkers += 1;
                continue;
            }
            match self.generated.get(&handle).map(|g| g.upload(device, queue)) {
                Some(Ok(texture)) => self.swap(device, handle, texture),
                Some(Err(e)) => {
                    log::warn!("{e}; drawing the missing-texture checker instead");
                    self.checker(device, queue, handle);
                    checkers += 1;
                }
                // The placeholder, and the checker of a generated texture
                // whose pixels did not fit: the checker again.
                None => {
                    let broken = self.broken.contains(&handle);
                    self.swap(device, handle, placeholder_texture(device, queue));
                    if broken {
                        self.broken.insert(handle);
                    }
                }
            }
        }
        self.recreate_made_targets(device);
        log::info!(
            "made {} textures again ({checkers} as the checker for now)",
            self.bind_groups.len()
        );
        checkers
    }

    /// Puts the checker under `handle`, marked broken: a caller using it as
    /// data (a normal map) leaves it out until a real image comes back.
    fn checker(&mut self, device: &Device, queue: &Queue, handle: Handle<Texture>) {
        self.swap(device, handle, placeholder_texture(device, queue));
        self.broken.insert(handle);
    }
}
