//! The 3D world's caches after the device was made again: what lived on
//! the lost device goes, what it was made from stays.
//!
//! The meshes keep their triangles, handles and revisions and upload
//! again on the next frame; the surface materials, the particles' pictures,
//! the skies' maps, the editor's previews and camera inset are made again
//! when next asked for (their egui ids went with the old UI backend); the
//! UI panels are drawn again into their textures, made again empty; a pick
//! in flight is forgotten, those queued behind it kept; each loaded model's images are
//! read again from its file and provided to the textures under the
//! handles they already have ([`Models::images_lost`]) — its meshes and
//! materials are not, so no mesh collider is rebuilt and nothing is
//! "reloaded".
//!
//! [`Models::images_lost`]: fanalor_assets::Models::images_lost

use fanalor_assets::{ImageSink, Materials, ModelSinks};

use super::World3D;

impl World3D {
    /// Lets go of every GPU object, keeping the meshes' triangles, and —
    /// with `materials` and `images` — uploads every loaded model's images
    /// to the new device again. Answers how many models took theirs.
    pub fn recreate(
        &mut self,
        materials: Option<&mut Materials>,
        images: Option<ImageSink<'_>>,
    ) -> usize {
        if let Some(meshes) = self.meshes.as_mut() {
            meshes.forget_gpu();
        }
        self.surfaces = Default::default();
        self.pictures = Default::default();
        self.skies = Default::default();
        self.previews = Default::default();
        self.picker.forget_flight();
        self.inset = Default::default();
        // Their textures are made again empty under the same handles.
        self.panels.forget_drawn();
        let (Some(materials), Some(images), Some(models), Some(meshes)) = (
            materials,
            images,
            self.models.models.as_mut(),
            self.meshes.as_mut(),
        ) else {
            return 0;
        };
        models.images_lost();
        models.install_images(&mut ModelSinks {
            meshes,
            materials,
            images: Some(images),
        })
    }
}
