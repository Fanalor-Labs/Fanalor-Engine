//! How large a texture would be, without making it: no device needed.

use std::path::Path;

use fanalor_render::glam::UVec2;
use fanalor_render::texture;

use super::render_texture;
use crate::error::AssetError;
use crate::path::AssetPath;

/// The size, in pixels, of the texture [`Textures`](super::Textures) would
/// make of `path` under `root`: an image's from its header, a render
/// texture's from its file. For a caller with no device — a run without a
/// window measuring a text with an icon in it. Reads the file every call:
/// keep the answer.
pub fn image_size(root: &Path, path: &AssetPath) -> Result<UVec2, AssetError> {
    if render_texture::is_render_texture(path.as_str()) {
        let file = render_texture::read_file(root, path)?;
        return Ok(UVec2::new(file.width, file.height));
    }
    let full = root.join(path.as_str());
    let bytes = crate::fs::read(&full).map_err(|source| AssetError::Read {
        path: full.clone(),
        source,
    })?;
    texture::image_size(&bytes)
        .map(UVec2::from)
        .map_err(|source| AssetError::Decode { path: full, source })
}

#[cfg(test)]
mod tests {
    use fanalor_testkit::scratch_root;

    use super::*;

    fn path(raw: &str) -> AssetPath {
        AssetPath::new(raw).expect("a path")
    }

    #[test]
    fn an_image_and_a_render_texture_are_as_large_as_they_say() {
        let root = scratch_root();
        image::RgbaImage::new(6, 2)
            .save(root.join("wide.png"))
            .expect("writes");
        std::fs::write(
            root.join("map.rendertexture.ron"),
            "(version: 1, width: 80000, height: 8)",
        )
        .expect("writes");
        let size = |raw| image_size(&root, &path(raw));
        assert_eq!(size("wide.png").expect("reads"), UVec2::new(6, 2));
        assert_eq!(
            size("map.rendertexture.ron").expect("reads"),
            UVec2::new(4096, 8),
            "as large as the engine makes it"
        );
        assert!(matches!(size("gone.png"), Err(AssetError::Read { .. })));
        std::fs::write(root.join("no.png"), "not a picture").expect("writes");
        assert!(matches!(size("no.png"), Err(AssetError::Decode { .. })));
    }
}
