//! The assets a draw reads looked up first: materials, and the icons rich
//! texts name.

use fanalor_assets::{ImageSink, Materials, Textures};
use fanalor_ecs::World;
use fanalor_render::GpuContext;
use fanalor_scene::{Decal3D, ParticleEmitter3D, Sprite3D};

use super::super::loading::Loading;
use super::super::App;

impl App {
    /// Points every sprite and tile layer naming a material at it — a
    /// spawned one, a path edited — before a draw reads them.
    /// Loads every 3D mesh's model, surface material and images too, and
    /// every 3D sprite's and emitter's image and atlas, and every decal's
    /// picture.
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
                &mut self.scenes.loading,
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
            fanalor_scene::decal3d::resolve_world(
                &self.world,
                textures,
                renderer.context().device(),
                renderer.context().queue(),
            );
        }
    }

    /// Brings in what the worlds resolved this frame asked for of pictures
    /// loaded without their smaller levels, and of textures with layers, a
    /// picture of each at most
    /// ([`Textures::update_levels`](fanalor_assets::Textures::update_levels)).
    /// Once a frame, after every resolve, which is when a texture with layers
    /// nothing asked for is let go.
    pub(in crate::app) fn update_texture_levels(&mut self) {
        if let (Some(textures), Some(renderer)) = (self.textures.as_mut(), self.renderer.as_ref()) {
            let materials = self.materials.as_ref();
            textures.sweep_layers(|images| materials.is_some_and(|m| m.names_layers(images)));
            // Without one asked for, no thread is started to make it.
            if textures.awaits_levels() {
                let context = renderer.context();
                textures.update_levels(
                    context.device(),
                    context.queue(),
                    self.scenes.loading.jobs(),
                );
            }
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

/// Makes the smaller levels `world`'s surfaces, particles and decals read
/// and lack, waiting for those alone: a picture kept — a screenshot, a thumbnail — must not
/// depend on what was loaded before it. After its resolve, which loads what
/// is not loaded at all.
pub(in crate::app) fn finish_texture_levels(
    world: &World,
    materials: &mut Materials,
    textures: &mut Textures,
    gpu: &GpuContext,
    loading: &mut Loading,
) {
    if !textures.awaits_levels() {
        return;
    }
    let mut wanted = fanalor_scene::mesh_instance3d::resolve_materials(world, materials, textures);
    let sprites = world.query::<Sprite3D>();
    let emitters = world.query::<ParticleEmitter3D>();
    let decals = world.query::<Decal3D>();
    let whole = sprites
        .filter_map(|(_, sprite)| sprite.whole_image())
        .chain(emitters.filter_map(|(_, emitter)| emitter.whole_image()))
        .chain(decals.filter_map(|(_, decal)| decal.whole_image()));
    for (path, read_as) in whole {
        if !textures.is_ready_for(path, read_as) {
            wanted.pictures.push((path.clone(), read_as));
        }
    }
    if !wanted.is_empty() {
        wanted.finish(textures, gpu.device(), gpu.queue(), loading.jobs());
    }
}
