//! A side world's assets, looked up in the app's stores before it is
//! drawn: what the frame's resolve does for the app's world.

use fanalor_assets::ImageSink;

use super::super::spawning::resolve_entity;
use super::super::App;

impl App {
    /// Resolves what the open side worlds name against the app's stores:
    /// each new entity's textures, slicings and faces (never its sounds —
    /// a side world is never heard), the sprite materials, the models and
    /// surface materials its meshes name, its 3D sprites' and decals'
    /// images and its texts' icons. Before there is a device nothing is resolved, and the
    /// first frame with one resolves it all.
    pub(in crate::app) fn resolve_side_worlds(&mut self) {
        if self.side_worlds.len() == 0 {
            return;
        }
        let (Some(renderer), Some(textures), Some(materials)) = (
            self.renderer.as_ref(),
            self.textures.as_mut(),
            self.materials.as_mut(),
        ) else {
            return;
        };
        let device = renderer.context().device();
        let queue = renderer.context().queue();
        for side in self.side_worlds.worlds.values_mut() {
            let world = &mut side.world;
            for entity in std::mem::take(&mut side.unresolved) {
                if world.is_alive(entity) {
                    resolve_entity(
                        world,
                        entity,
                        Some((&mut *textures, device, queue)),
                        self.atlases.as_mut(),
                        self.fonts.as_mut(),
                        None,
                    );
                }
            }
            fanalor_scene::sprite_material::resolve_world(world, materials);
            // Models first: their materials and images are what the
            // surfaces below resolve.
            let images = ImageSink {
                textures: &mut *textures,
                device,
                queue,
            };
            self.world3d.resolve_models(world, materials, Some(images));
            self.world3d.resolve_surfaces(
                world,
                materials,
                textures,
                device,
                queue,
                &mut self.scenes.loading,
            );
            fanalor_scene::sprite3d::resolve_world(
                world,
                textures,
                self.atlases.as_mut(),
                device,
                queue,
            );
            fanalor_scene::particles3d::resolve_world(
                world,
                textures,
                self.atlases.as_mut(),
                device,
                queue,
            );
            fanalor_scene::decal3d::resolve_world(world, textures, device, queue);
            if let Some(atlases) = self.atlases.as_mut() {
                fanalor_scene::text::icons::resolve_world(world, atlases, textures, device, queue);
            }
        }
    }
}
