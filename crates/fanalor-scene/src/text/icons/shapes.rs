//! The shape of the images a text's `[icon=…]` tags name, for a layout
//! made before — or without — loading them to a device.

use std::collections::HashMap;
use std::path::Path;

use fanalor_assets::{image_size, AssetPath, Atlases, Textures};

use super::{find, loaded_aspect, unresolved, Picture, TextIcon};
use crate::text::Text;

/// Width over height of the images icons name whole, as their files say:
/// read once a path, so a text measured every frame reads no file.
#[derive(Debug, Default)]
pub struct IconShapes {
    by_path: HashMap<AssetPath, f32>,
}

impl IconShapes {
    /// Forgets what `path`'s file said: it changed.
    pub fn forget(&mut self, path: &AssetPath) {
        self.by_path.remove(path);
    }

    /// `text`'s icons as the draw will resolve them
    /// ([`resolve_world`](super::resolve_world)), but for their textures,
    /// which a layout does not need; `None` when the ones it holds are up
    /// to date. One that names nothing is square, as it is drawn, and it is
    /// the draw that says why. An image `textures` does not hold is
    /// measured from its file under `root`.
    pub(in crate::text) fn of(
        &mut self,
        text: &Text,
        atlases: Option<&mut Atlases>,
        textures: Option<&Textures>,
        root: &Path,
    ) -> Option<Vec<TextIcon>> {
        if !text.rich || !text.content.contains("[icon=") {
            return None;
        }
        let wanted = unresolved(text)?;
        let atlases = atlases?;
        let shaped = |reference: &String| {
            let aspect = match find(reference, atlases) {
                Ok(Picture::Frame { aspect, .. }) => aspect,
                Ok(Picture::Image(path)) => self.image(&path, textures, root),
                Err(_) => 1.0,
            };
            TextIcon {
                aspect,
                ..TextIcon::unresolved(reference)
            }
        };
        Some(wanted.iter().map(shaped).collect())
    }

    fn image(&mut self, path: &AssetPath, textures: Option<&Textures>, root: &Path) -> f32 {
        let loaded = textures.and_then(|t| Some(loaded_aspect(t, t.by_path_handle(path)?)));
        if let Some(aspect) = loaded {
            return aspect;
        }
        if let Some(&aspect) = self.by_path.get(path) {
            return aspect;
        }
        let aspect = match image_size(root, path) {
            Ok(size) => size.x as f32 / size.y.max(1) as f32,
            Err(e) => {
                // The missing-texture checker it is drawn as is square.
                log::warn!("{e}; an icon of it is measured as a square");
                1.0
            }
        };
        self.by_path.insert(path.clone(), aspect);
        aspect
    }
}
