//! Reading a texture's file: the only place textures touch the disk.

use std::path::Path;

use fanalor_gltf::Limits;
use fanalor_render::texture::{
    decode_image, decode_image_within, DecodedImage, TextureLevels, TextureUse, MAX_DECODE_SIDE,
};

use crate::error::AssetError;
use crate::models::{prepare, ModelLabel};
use crate::path::AssetPath;

/// Reads and decodes `path` under `root`: the only place textures touch the
/// disk, and needing no device, safe on any thread. A render texture is
/// [`AssetError::MadeNotRead`], unread: every caller — the store, a
/// preload, a decode for later, a silhouette — is told so by type.
pub(crate) fn decode_file(root: &Path, path: &AssetPath) -> Result<DecodedImage, AssetError> {
    // Safe to join because `AssetPath` has already refused anything that
    // could climb out of the root. That check lives in the constructor
    // precisely so it cannot be forgotten here.
    let full = root.join(path.as_str());
    // A render texture's file is its size, not its pixels: never a PNG.
    if super::is_render_texture(path.as_str()) {
        return Err(AssetError::MadeNotRead(full));
    }
    let bytes = crate::fs::read(&full).map_err(|source| AssetError::Read {
        path: full.clone(),
        source,
    })?;
    decode_image(&bytes).map_err(|source| AssetError::Decode { path: full, source })
}

/// A picture's pixels and the levels of it each use asked for: everything
/// of a texture that is made off the GPU, on any thread.
#[derive(Debug)]
pub(crate) struct Picture {
    pub image: DecodedImage,
    pub levels: Vec<TextureLevels>,
}

impl Picture {
    /// `image` with its levels made for each of `uses`.
    pub fn of(image: DecodedImage, uses: &[TextureUse]) -> Self {
        Self {
            levels: TextureLevels::of_each(&image, uses),
            image,
        }
    }
}

/// [`decode_file`], and the levels each of `uses` reads.
pub(crate) fn decode_picture(
    root: &Path,
    path: &AssetPath,
    uses: &[TextureUse],
) -> Result<Picture, AssetError> {
    decode_file(root, path).map(|image| Picture::of(image, uses))
}

/// A picture already in the store read a second time, for levels it was
/// loaded without: its file's, or for an image inside a model the model's
/// bytes of it — the whole model parsed for them under `limits`, off the
/// frame.
pub(super) fn read_again(
    root: &Path,
    path: &AssetPath,
    uses: &[TextureUse],
    limits: &Limits,
) -> Result<Picture, AssetError> {
    let Some((model, ModelLabel::Image(index))) = ModelLabel::split(path) else {
        return decode_picture(root, path, uses);
    };
    let full = || root.join(path.as_str());
    let missing = |why: String| AssetError::Read {
        path: full(),
        source: std::io::Error::other(why),
    };
    let prepared = prepare(root, &model, limits).map_err(|refused| missing(refused.reason))?;
    let bytes = prepared
        .images
        .into_iter()
        .nth(index)
        .and_then(|image| image.encoded)
        .ok_or_else(|| missing(format!("the model holds no image {index}")))?;
    let image =
        decode_image_within(&bytes, MAX_DECODE_SIDE).map_err(|source| AssetError::Decode {
            path: full(),
            source,
        })?;
    Ok(Picture::of(image, uses))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_render_texture_is_made_not_read_and_its_sprites_trace_nothing() {
        let root = fanalor_testkit::scratch_root();
        std::fs::write(
            root.join("map.rendertexture.ron"),
            "(version: 1, width: 8, height: 8)",
        )
        .expect("writes");
        let path = AssetPath::new("map.rendertexture.ron").expect("a path");
        assert!(matches!(
            decode_file(&root, &path),
            Err(AssetError::MadeNotRead(_))
        ));
        let decoded = crate::DecodedTexture::decode(&root, path.clone());
        assert_eq!(decoded.path(), &path);
        let mut silhouettes = crate::Silhouettes::new(&*root);
        let rect = [0, 0, 8, 8];
        silhouettes.ensure(&path, rect, 128);
        assert_eq!(silhouettes.get(&path, rect, 128).map(<[_]>::len), Some(0));
    }
}
