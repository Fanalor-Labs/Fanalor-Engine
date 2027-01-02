//! Pictures of a headless run: the world as the player would draw it,
//! read back to the CPU.

mod picture;
mod side_world;

pub use picture::{Screenshot, ScreenshotError};

use fanalor_assets::Textures;
use fanalor_render::{Filter, RenderTarget, Renderer};

use super::Headless;
use crate::app::draw::resolve::finish_texture_levels;
use crate::app::draw::world::WorldDraw;
use crate::app::draw::{frame, shots};
use crate::app::ui_frame::resolve_world_textures;

impl Headless {
    /// Draws the world, `width` by `height` pixels, through the scene's
    /// active camera — lit, graded, HUD and all — and reads it back.
    ///
    /// The first call makes a device (a software one in CI) and uploads the
    /// world's textures; later calls reuse them, resizing the targets if the
    /// size changed. [`ScreenshotError::NoDevice`] where there is no adapter
    /// at all, [`ScreenshotError::DeviceLost`] while the device is lost —
    /// nothing is drawn; the call noticing a loss logs it and makes the
    /// device and every store again, so the next call draws (decision d158) —
    /// [`ScreenshotError::Readback`] where the GPU never handed the picture
    /// back.
    ///
    /// The HUD is laid out and scaled for `width` × `height`, as a window
    /// that size would draw it. At the session's `with_screen` size that is
    /// where its controls are hit-tested; a shot of another size shows them
    /// elsewhere, so check a click against a shot at the `with_screen` size.
    pub fn screenshot(&mut self, width: u32, height: u32) -> Result<Screenshot, ScreenshotError> {
        let (width, height) = (width.max(1), height.max(1));
        self.ensure_renderer(width, height)?;
        if !self.app.gpu_usable() {
            return Err(ScreenshotError::DeviceLost);
        }
        let gpu_timing = self.gpu_timing;
        // The frame's HUD screen (`App::hud`) — what the controls were
        // hit-tested on this frame, the game's multiplier as it was when the
        // frame began included — so a shot the size of the session's
        // `with_screen` draws the controls exactly where they are
        // hit-tested. One of another size lays the HUD out for itself, by
        // the same rule and multiplier, as a window that size would, so a
        // click aimed off it can miss: check clicks against a shot at the
        // `with_screen` size.
        let scale = self
            .app
            .hud
            .sized(
                fanalor_render::glam::Vec2::new(width as f32, height as f32),
                &self.app.ui_scaling,
            )
            .scale();
        if let Some(renderer) = self.app.renderer.as_mut() {
            renderer.set_gpu_timing(gpu_timing);
        }
        // The models only side worlds dropped since named go, as a
        // window's frame lets them go.
        self.app.release_dropped_side_worlds();
        self.app.resolve_materials();
        if let (Some(renderer), Some(textures), Some(materials)) = (
            self.app.renderer.as_ref(),
            self.app.textures.as_mut(),
            self.app.materials.as_mut(),
        ) {
            let (gpu, loading) = (renderer.context(), &mut self.app.scenes.loading);
            finish_texture_levels(&self.app.world, materials, textures, gpu, loading);
        }
        self.app.resolve_text_icons();
        self.app.draw_ui_panels();
        // What the window's draw does first: GPU emitters run the steps they
        // owe, so a shot shows where their particles are now.
        self.app.step_gpu_particles();
        self.app.update_skinned_meshes();
        let app = &mut self.app;
        let (
            Some(renderer),
            Some(textures),
            Some(atlases),
            Some(fonts),
            Some(target),
            Some(graded),
        ) = (
            app.renderer.as_mut(),
            app.textures.as_mut(),
            app.atlases.as_ref(),
            app.fonts.as_mut(),
            app.scene_target.as_mut(),
            app.post_target.as_mut(),
        )
        else {
            return Err(ScreenshotError::NoDevice);
        };
        renderer.begin_frame();
        let device = renderer.context().device().clone();
        let queue = renderer.context().queue().clone();
        target.resize(&device, width, height);
        graded.resize(&device, width, height);
        renderer.camera.aspect = width as f32 / height as f32;
        // The scene's own camera frames the shot, as in the player.
        app.framing.apply(&app.world, &mut renderer.camera);
        // A texture a tick named since the last shot.
        resolve_world_textures(&mut app.world, textures, &device, &queue);
        fanalor_scene::camera::target::resolve_world(&mut app.world, textures, &device, &queue);
        let shown =
            fanalor_scene::camera::shown_by_3d(&app.world, app.materials.as_ref(), &*textures);
        let frame = fanalor_scene::camera::frame_shots_showing(&app.world, (width, height), &shown);
        let plan = frame::plan(&frame);
        let frame_shots = frame::flat_shots(&frame);
        if plan != frame::Plan::Flat || shots::needs_shots(&frame_shots) {
            fanalor_scene::text::prepare(&app.world, fonts, scale);
            fonts.upload(textures, &device, &queue);
        }
        if plan != frame::Plan::Flat {
            let root = app
                .asset_root
                .clone()
                .unwrap_or_else(fanalor_assets::default_root);
            frame::FrameDraw {
                shots: shots::ShotDraw {
                    world: &app.world,
                    renderer,
                    textures,
                    atlases,
                    fonts,
                    silhouettes: app.silhouettes.as_mut(),
                    sorting_layers: &app.sorting_layers,
                    batch: &mut app.frame_batch,
                    tile_meshes: &mut app.tile_meshes,
                    gpu_rings: &app.gpu_rings,
                    skins: &app.skinned_meshes,
                    materials: app.materials.as_ref(),
                    material_bank: &mut app.material_bank,
                    pool: &mut app.camera_pool,
                    elapsed: app.elapsed,
                    controls: &app.ui_controls,
                },
                world3d: &mut app.world3d,
                root: &root,
                scale,
            }
            .draw(&frame, plan, Some(&*graded), (width, height));
            let rgba =
                fanalor_render::read_rgba8(renderer.context(), graded.texture(), width, height)?;
            return Ok(Screenshot {
                width,
                height,
                rgba,
            });
        }
        app.world3d.warn_cycles(&frame);
        if shots::needs_shots(&frame_shots) {
            let rects = shots::ShotDraw {
                world: &app.world,
                renderer,
                textures,
                atlases,
                fonts,
                silhouettes: app.silhouettes.as_mut(),
                sorting_layers: &app.sorting_layers,
                batch: &mut app.frame_batch,
                tile_meshes: &mut app.tile_meshes,
                gpu_rings: &app.gpu_rings,
                skins: &app.skinned_meshes,
                materials: app.materials.as_ref(),
                material_bank: &mut app.material_bank,
                pool: &mut app.camera_pool,
                elapsed: app.elapsed,
                controls: &app.ui_controls,
            }
            .draw(&frame_shots, (width, height));
            let hud = shots::hud(
                (&app.world, &app.ui_controls),
                atlases,
                textures,
                fonts,
                (width, height),
                scale,
            );
            let hud_mesh = hud.upload(&device, &queue);
            let white = renderer.white_bind_group().clone();
            let hud_draws = hud_draws(&hud, textures, &white);
            let placed = shots::placed(&app.camera_pool, &rects);
            renderer.composite(
                graded,
                &placed,
                fanalor_render::Layer {
                    mesh: hud_mesh.as_ref(),
                    draws: &hud_draws,
                },
            );
            let rgba =
                fanalor_render::read_rgba8(renderer.context(), graded.texture(), width, height)?;
            return Ok(Screenshot {
                width,
                height,
                rgba,
            });
        }
        WorldDraw {
            world: &app.world,
            renderer,
            textures,
            atlases,
            fonts,
            silhouettes: app.silhouettes.as_mut(),
            sorting_layers: &app.sorting_layers,
            batch: &mut app.frame_batch,
            buffers: &mut app.batch_buffers,
            tile_meshes: &mut app.tile_meshes,
            gpu_rings: &app.gpu_rings,
            skins: &app.skinned_meshes,
            materials: app.materials.as_ref(),
            material_bank: &mut app.material_bank,
            elapsed: app.elapsed,
            scale,
            controls: &app.ui_controls,
        }
        .into_targets(target, graded);
        let rgba = fanalor_render::read_rgba8(renderer.context(), graded.texture(), width, height)?;
        Ok(Screenshot {
            width,
            height,
            rgba,
        })
    }

    /// Makes the device, the texture store and the targets the first time.
    fn ensure_renderer(&mut self, width: u32, height: u32) -> Result<(), ScreenshotError> {
        let app = &mut self.app;
        if app.renderer.is_some() {
            return Ok(());
        }
        let renderer = Renderer::headless(width, height).ok_or(ScreenshotError::NoDevice)?;
        let root = app
            .asset_root
            .clone()
            .unwrap_or_else(fanalor_assets::default_root);
        let device = renderer.context().device();
        let queue = renderer.context().queue();
        let format = renderer.context().format();
        let mut textures = Textures::new(device, queue, renderer.texture_layout(), root);
        textures.set_filter(app.texture_filter);
        textures.set_target_format(format);
        resolve_world_textures(&mut app.world, &mut textures, device, queue);
        app.scene_target = Some(RenderTarget::new(
            device,
            "headless-scene",
            format,
            width,
            height,
            Filter::Linear,
        ));
        app.post_target = Some(RenderTarget::new(
            device,
            "headless-graded",
            format,
            width,
            height,
            Filter::Linear,
        ));
        app.textures = Some(textures);
        app.renderer = Some(renderer);
        Ok(())
    }
}

/// The HUD batch's draws: each range against its texture, or `white`.
fn hud_draws<'a>(
    hud: &fanalor_scene::SpriteBatch,
    textures: &'a Textures,
    white: &'a fanalor_render::wgpu::BindGroup,
) -> Vec<fanalor_render::MeshDraw2D<'a>> {
    hud.ranges
        .iter()
        .map(|range| fanalor_render::MeshDraw2D {
            texture: match range.texture {
                Some(handle) => textures.bind_group(handle),
                None => white,
            },
            normal: None,
            light_layers: fanalor_render::DEFAULT_LIGHT_LAYERS,
            primitives: range.primitives.clone(),
            material: None,
        })
        .collect()
}
