//! The 3D world's caches after the device was made again: what lived on
//! the lost device goes, what it was made from stays.
//!
//! The meshes keep their triangles and handles and upload again on the
//! next frame; the surface materials, the skies' maps, the editor's
//! previews, picks and camera inset are made again when next asked for
//! (their egui ids went with the old UI backend); each loaded model is
//! imported again, which provides its images to the textures under the
//! handles they already have.

use fanalor_assets::{AssetPath, ImageSink, Materials};

use super::World3D;

impl World3D {
    /// Lets go of every GPU object, keeping the meshes' triangles, and —
    /// with `materials` and `images` — imports every loaded model again so
    /// its images are on the new device. Answers how many models.
    pub fn recreate(
        &mut self,
        materials: Option<&mut Materials>,
        images: Option<ImageSink<'_>>,
    ) -> usize {
        if let Some(meshes) = self.meshes.as_mut() {
            meshes.forget_gpu();
        }
        self.surfaces = Default::default();
        self.skies = Default::default();
        self.previews = Default::default();
        self.model_previews = Default::default();
        self.picker = Default::default();
        self.inset = Default::default();
        let (Some(materials), Some(mut images)) = (materials, images) else {
            return 0;
        };
        let paths: Vec<AssetPath> = self
            .models
            .models
            .iter()
            .flat_map(|models| models.paths().cloned())
            .collect();
        for path in &paths {
            self.reload_model(path, materials, Some(images.reborrow()));
        }
        paths.len()
    }
}
