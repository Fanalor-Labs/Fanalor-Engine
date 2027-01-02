//! The assets a draw reads looked up first: materials, and the icons rich
//! texts name.

use fanalor_assets::ImageSink;

use super::super::App;

impl App {
    /// Points every sprite and tile layer naming a material at it — a
    /// spawned one, a path edited — before a draw reads them.
    /// Loads every 3D mesh's model, surface material and images too, and
    /// every 3D sprite's and emitter's image and atlas.
    pub(in crate::app) fn resolve_materials(&mut self) {
        if let Some(materials) = self.materials.as_mut() {
            fanalor_scene::sprite_material::resolve_world(&mut self.world, materials);
        }
        // Models first: their materials and images are what the surfaces
        // below resolve.
        self.resolve_models();
        if let (Some(materials), Some(textures), Some(renderer)) = (
            self.materials.as_mut(),
            self.textures.as_mut(),
            self.renderer.as_ref(),
        ) {
            self.world3d.resolve_surfaces(
                &self.world,
                materials,
                textures,
                renderer.context().device(),
                renderer.context().queue(),
            );
        }
        if let (Some(textures), Some(renderer)) = (self.textures.as_mut(), self.renderer.as_ref()) {
            fanalor_scene::sprite3d::resolve_world(
                &self.world,
                textures,
                self.atlases.as_mut(),
                renderer.context().device(),
                renderer.context().queue(),
            );
            fanalor_scene::particles3d::resolve_world(
                &self.world,
                textures,
                self.atlases.as_mut(),
                renderer.context().device(),
                renderer.context().queue(),
            );
        }
    }

    /// Loads every model a 3D mesh, surface material or mesh collider names
    /// a part of. Without a renderer — a headless server, a window not up
    /// yet — only the models mesh colliders name, without their images;
    /// the renderer's first frame uploads those images.
    pub(in crate::app) fn resolve_models(&mut self) {
        let Some(materials) = self.materials.as_mut() else {
            return;
        };
        let images = match (self.textures.as_mut(), self.renderer.as_ref()) {
            (Some(textures), Some(renderer)) => Some(ImageSink {
                textures,
                device: renderer.context().device(),
                queue: renderer.context().queue(),
            }),
            _ => None,
        };
        self.world3d.resolve_models(&self.world, materials, images);
    }

    /// Loads the atlases and textures rich texts' `[icon=…]` tags name —
    /// every frame, as a language switch can bring an icon; a scan for the
    /// tag when nothing changed.
    pub(in crate::app) fn resolve_text_icons(&mut self) {
        if let (Some(renderer), Some(atlases), Some(textures)) = (
            self.renderer.as_ref(),
            self.atlases.as_mut(),
            self.textures.as_mut(),
        ) {
            fanalor_scene::text::icons::resolve_world(
                &mut self.world,
                atlases,
                textures,
                renderer.context().device(),
                renderer.context().queue(),
            );
        }
    }
}
