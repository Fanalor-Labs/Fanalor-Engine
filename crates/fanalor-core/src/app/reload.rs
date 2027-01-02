//! Hot reload: the files the watcher saw change, applied between the clock
//! and the render.

use super::App;

impl App {
    /// Applies whatever the watcher saw since the last frame.
    ///
    /// Between the clock and the render, so a texture that changed this frame
    /// is on screen this frame rather than next. Costs one non-blocking
    /// `try_recv` when nothing changed, which is almost every frame.
    pub(super) fn reload_changed_assets(&mut self) {
        let _reload = fanalor_profile::scope("asset reload");
        if self.watcher.is_none() {
            return;
        }
        // A model's buffers may have any name: the watcher is told each
        // one the models — and the clips read out of them — named, so its
        // extension filter passes it on.
        let mut named = self.world3d.take_model_dependencies();
        named.extend(self.take_clip_dependencies());
        let Some(watcher) = self.watcher.as_mut() else {
            return;
        };
        if !named.is_empty() {
            watcher.also_watch(named);
        }
        let changed = watcher.drain();
        if changed.is_empty() {
            return;
        }
        self.reload_assets(changed);
    }

    /// Reloads each of `changed` in whichever store holds it, as a change
    /// the watcher saw: what [`Headless::reload`](crate::Headless::reload)
    /// drives without a watcher.
    pub(super) fn reload_assets(&mut self, changed: Vec<fanalor_assets::AssetPath>) {
        // Sounds first, and on their own: a clip needs no device, so a run
        // whose renderer is not up yet still hears the edit.
        let mut images = Vec::with_capacity(changed.len());
        for path in changed {
            // Every asset thumbnail whose walk holds it — the file's own, a
            // prefab's naming it, however deep — is keyed again, and drawn
            // again unless its new key is kept.
            self.asset_thumbnails.file_changed(&path);
            self.icon_shapes.forget(&path);
            // A sound reaches its own clip and every clip a settings file
            // makes of it.
            let reloaded = match self.clips.as_mut() {
                Some(clips) => clips.reload(&path),
                None => Vec::new(),
            };
            if !reloaded.is_empty() {
                for clip in reloaded {
                    self.scene_audio.restart(&self.world, clip, &mut self.audio);
                }
                continue;
            }
            // A clip is read by its players next frame, a machine by its
            // animators. A model's clips are read again with it, and the
            // model goes on to its prefab and parts below.
            if self.reload_animation_clip(&path) || self.reload_state_machine(&path) {
                continue;
            }
            // A prefab's instances take the edit, but for what they override.
            // A model is a prefab and its parts too: its meshes, materials
            // and images are swapped in below as well — and so is a buffer
            // a model's prefab read its skins from, which holds the
            // meshes' vertices too.
            let model = fanalor_assets::watch::is_model(path.as_str())
                || self
                    .prefabs
                    .as_ref()
                    .is_some_and(|prefabs| !prefabs.models_reading(&path).is_empty());
            if self.reload_prefab(&path) && !model {
                continue;
            }
            // A material, or a shader one names: compiled again next draw.
            if self
                .materials
                .as_mut()
                .is_some_and(|materials| materials.reload(&path))
            {
                continue;
            }
            // Strings land in their texts next frame.
            if self.locale.reload(&path) {
                continue;
            }
            // Nor do the bindings.
            if self.reload_input_map(&path) {
                continue;
            }
            if self.reload_sorting_layers(&path) {
                continue;
            }
            if self.reload_bus_layout(&path) {
                continue;
            }
            // Its interpolation switch, the UI's scaling and the decals'
            // limit now, as the game's ticks go by them; the rest read again by the next 3D frame, if one
            // read them.
            let root = self
                .asset_root
                .clone()
                .unwrap_or_else(fanalor_assets::default_root);
            if self.reload_physics_interpolation(&path, &root) {
                self.load_ui_scaling(&root);
                self.load_decal_limit(&root);
                self.world3d.reload_settings(&path, &root);
                continue;
            }
            if self.world3d.reload_settings(&path, &root) {
                continue;
            }
            // A sky's panorama: its light is made again by the next frame.
            if self.world3d.reload_panorama(&path) {
                continue;
            }
            // A face needs no device either: its atlas starts over and is
            // re-rasterized and uploaded by the next draw.
            if self.fonts.as_mut().is_some_and(|fonts| fonts.reload(&path)) {
                continue;
            }
            // A model with no renderer — a headless server's mesh
            // colliders: its triangles now, its images when one arrives.
            if self.renderer.is_none() {
                if let Some(materials) = self.materials.as_mut() {
                    if self.world3d.reload_model(&path, materials, None).is_some() {
                        continue;
                    }
                }
            }
            images.push(path);
        }

        let (Some(textures), Some(atlases), Some(renderer)) = (
            self.textures.as_mut(),
            self.atlases.as_mut(),
            self.renderer.as_ref(),
        ) else {
            return;
        };

        let device = renderer.context().device();
        for path in images {
            // Traced outlines go stale with their pixels, whichever store
            // answers below; they are traced again when next asked for.
            if let Some(silhouettes) = self.silhouettes.as_mut() {
                silhouettes.reload(&path);
            }
            // A re-cut sheet changes no pixels, and a repainted one changes no
            // slicing, so whichever store owns the path answers and the other
            // ignores it.
            if atlases.reload(&path) {
                continue;
            }
            // A model, or a buffer one reads: its parts swap in under
            // their handles, and an image of it that is a layer in its place.
            if let Some(materials) = self.materials.as_mut() {
                if let Some(images) = self.world3d.reload_model(
                    &path,
                    materials,
                    Some(fanalor_assets::ImageSink {
                        textures: &mut *textures,
                        device,
                        queue: renderer.context().queue(),
                    }),
                ) {
                    textures.reload_layers(device, renderer.context().queue(), &path);
                    // Each embedded image's view was swapped like a
                    // texture's: a thumbnail of it must follow.
                    if let Some(egui) = self.egui.as_mut() {
                        for handle in images {
                            self.thumbnails.refresh(egui, device, textures, handle);
                        }
                    }
                    continue;
                }
            }
            if !textures.reload(device, renderer.context().queue(), &path) {
                continue;
            }
            // The handle survived the swap; the view behind it did not. A
            // thumbnail still pointing at the old view draws a texture that has
            // been destroyed, which is a validation error rather than a stale
            // picture.
            let (Some(egui), Some(handle)) = (self.egui.as_mut(), textures.by_path_handle(&path))
            else {
                continue;
            };
            self.thumbnails.refresh(egui, device, textures, handle);
        }
    }
}
