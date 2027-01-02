//! Drawing one 3D shot: a camera's view of the world — an entity's, or
//! the editor's — culled into the draw list, lit, shadowed, through its
//! curve into its target.

use fanalor_assets::Meshes;
use fanalor_ecs::Entity;
use fanalor_jobs::JobPool;
use fanalor_render::render3d::{
    Decals3D, LampCasters3D, Look3D, Overlay3D, ParticleDraws3D, Scene3D, ShadowCasters3D, View3D,
};
use fanalor_render::{Layer, RenderTarget, Renderer};
use fanalor_scene::camera::Shot3D;
use fanalor_scene::camera3d;
use fanalor_scene::draw3d::{Stores3D, PARALLEL_FROM};
use fanalor_scene::lighting3d::Preview3D;
use fanalor_scene::{CameraClear, LightUnits, MeshInstance3D, Sprite3D, UiPanel3D};

use super::clear::clear;
use super::draws::view_draws;
use super::lights::Seer;
use super::{decals, eye_of, from_sky, shadows, EditorView3D, Picture3D, Sources3D, World3D};

/// The eye the editor's 3D view adapts its automatic exposure as: none a
/// camera entity's [`eye_of`] answers, so the view and the game's camera
/// adapt apart.
const EDITOR_EYE: u64 = u64::MAX;

/// What a shot is drawn through: a camera entity's view, the editor's,
/// or one framing a side world (`framed.rs`).
pub(super) struct Eye3D<'a> {
    /// The camera entity, `None` for the editor's view or a framing one.
    pub camera: Option<Entity>,
    /// The render texture it draws into: what it shows nothing of.
    pub target: Option<fanalor_assets::Handle<fanalor_render::Texture>>,
    /// The editor's view, whose pick and outline follow its picture.
    pub editor: Option<&'a EditorView3D>,
    pub view: View3D,
    pub clear: CameraClear,
    pub look: Look3D,
    pub preview: Preview3D,
    pub overlay: Overlay3D,
}

impl World3D {
    /// Draws `world` through `shot` into `output` — the window for `None`
    /// — and `ui` over it, as `picture` says: an overlay starts transparent
    /// where the camera's clear would have filled it, a render texture is
    /// written in straight alpha. `sources` are the world and the stores
    /// its surfaces draw from, resolved before the frame.
    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        sources: Sources3D<'_>,
        shot: &Shot3D,
        output: Option<&RenderTarget>,
        picture: Picture3D,
        ui: Layer<'_>,
    ) {
        let world = sources.world;
        let (width, height) = match output {
            Some(target) => (target.width(), target.height()),
            None => {
                let config = renderer.context().config();
                (config.width, config.height)
            }
        };
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        let camera = shot.entity;
        let Some(view) = camera3d::view(world, camera, aspect) else {
            return;
        };
        if let Some(problem) = shot.camera.projection.problem() {
            if self.projection_warned.insert((camera, problem)) {
                log::warn!(
                    "the Camera3D on {camera:?} cannot draw as set: {problem}; drawn corrected"
                );
            }
        }
        let units = self.settings.unwrap_or_default().light_units;
        let mut look = shot.camera.look(units);
        look.eye = eye_of(camera);
        if units == LightUnits::Physical {
            if let Some(problem) = shot.camera.exposure.problem() {
                if self.exposure_warned.insert((camera, problem)) {
                    log::warn!("the Camera3D on {camera:?}: {problem}");
                }
            }
        }
        if picture != Picture3D::Texture {
            self.last_exposed = Some((camera, look.exposure));
        }
        let eye = Eye3D {
            camera: Some(camera),
            target: shot.target,
            editor: None,
            view,
            clear: shot.camera.clear,
            look,
            preview: Preview3D::OFF,
            overlay: Overlay3D::NONE,
        };
        self.draw_eye(renderer, sources, &eye, output, picture, ui);
    }

    /// Draws the editor's 3D view of `sources.world` into `output`, opaque
    /// and with nothing over it: through `asked`'s camera at the target's
    /// aspect, lit by its preview where it has one, with its overlay, the
    /// world's background behind, through the scene's active 3D camera's
    /// curve and grade (the default's with none), so the view looks as the
    /// game will. The selection's outline over it, and the pick it asks
    /// for drawn after it from the same draw list — `sources`' merged
    /// worlds drawn in it, but in neither.
    pub fn draw_view(
        &mut self,
        renderer: &mut Renderer,
        sources: Sources3D<'_>,
        asked: &EditorView3D,
        output: &RenderTarget,
    ) {
        let aspect = output.width().max(1) as f32 / output.height().max(1) as f32;
        let world = sources.world;
        let units = self.settings.unwrap_or_default().light_units;
        let mut look = camera3d::active(world)
            .and_then(|e| world.get::<fanalor_scene::Camera3D>(e))
            .map_or_else(Look3D::default, |camera| camera.look(units));
        look.eye = EDITOR_EYE;
        let eye = Eye3D {
            camera: None,
            target: None,
            editor: Some(asked),
            view: asked.projection.view(asked.placement, aspect),
            clear: CameraClear::Background,
            look,
            preview: asked.preview,
            overlay: asked.overlay,
        };
        self.draw_eye(
            renderer,
            sources,
            &eye,
            Some(output),
            Picture3D::Opaque,
            Layer::EMPTY,
        );
    }

    /// Draws `sources.world` through `eye` into `output`, as
    /// [`draw`](Self::draw) says.
    pub(super) fn draw_eye(
        &mut self,
        renderer: &mut Renderer,
        sources: Sources3D<'_>,
        eye: &Eye3D<'_>,
        output: Option<&RenderTarget>,
        picture: Picture3D,
        ui: Layer<'_>,
    ) {
        let world = sources.world;
        let view = eye.view;
        let seer = match (eye.camera, eye.editor) {
            (Some(camera), _) => Seer::Camera(camera),
            (None, Some(_)) => Seer::EditorView,
            (None, None) => Seer::Framed,
        };
        let mut gathered = self.lighting(world, seer, &view).with_preview(eye.preview);
        // Asked of the device only when a light casts, so a project's size
        // past the device's limit is said where a shadow would show it.
        let settings = self.settings.unwrap_or_default();
        let tiles = settings.lamp_shadow_tiles as usize;
        let lamps = tiles > 0 && !gathered.casting_lamps.is_empty();
        if gathered.shadow.is_some() || lamps {
            let resolution = renderer.shadow_resolution(settings.shadow_resolution);
            gathered.fit_shadow(&view, resolution);
            if lamps {
                let eye = (eye.look.eye, seer);
                self.fit_lamps(&mut gathered, eye, (&view, resolution, tiles));
            }
        }
        let meshes = self.meshes.get_or_insert_with(Meshes::new);
        meshes.upload(renderer.context().device(), renderer.context().queue());
        // Sprites and UI panels are candidates as meshes are: all count
        // toward the cull and the light picking going parallel. Panels
        // are the frame's world's alone.
        let count = std::iter::once(world)
            .chain(sources.merged.iter().map(|m| m.world))
            .map(|world| {
                world
                    .components::<MeshInstance3D>()
                    .map_or(0, |all| all.len())
                    + world.components::<Sprite3D>().map_or(0, |all| all.len())
            })
            .sum::<usize>()
            + world.components::<UiPanel3D>().map_or(0, |all| all.len());
        let long = count >= PARALLEL_FROM
            || count * gathered.punctual.len() >= fanalor_scene::draw3d::LIGHT_PARALLEL_FROM;
        let jobs = if long {
            Some(
                &*self
                    .jobs
                    .get_or_insert_with(JobPool::with_available_parallelism),
            )
        } else {
            None
        };
        self.list.rebuild_merged(
            world,
            sources.merged,
            &view,
            Stores3D {
                images: Some(sources.textures),
                atlases: Some(sources.atlases),
                target: eye.target,
                panels: Some(&self.panels),
                ..Stores3D::new(meshes, sources.materials)
            },
            jobs,
        );
        let crowded = self.list.light(&gathered, jobs);
        self.warn_crowded(crowded);
        self.decals_warned.say(self.list.decals.crowded);
        self.list.cast_shadows(gathered.lighting.shadow.as_ref());
        self.list.cast_lamps(&gathered);
        let meshes = self.meshes.get_or_insert_with(Meshes::new);
        self.surfaces.prepare(
            renderer,
            sources.materials,
            sources.textures,
            &[
                &self.list.draws,
                &self.list.caster_draws,
                &self.list.lamp_draws,
            ],
        );
        self.pictures
            .prepare(renderer, sources.textures, &self.list.particle_draws);
        // A handle of it, as the renderer is drawn with below.
        let white = renderer.white_bind_group().clone();
        let (draws, particles) = view_draws(
            &self.list,
            (meshes, &self.surfaces),
            (&self.pictures, &white),
        );
        let (caster_draws, cascades) = shadows::caster_draws(&self.list, meshes, &self.surfaces);
        let (lamp_draws, lamp_tiles) = shadows::lamp_draws(&self.list, meshes, &self.surfaces);
        // Drawn only by a shot clearing to it (`clear`'s rule).
        let shows = matches!(eye.clear, CameraClear::Background) && picture != Picture3D::Overlay;
        let resolved = self.skies.resolve(
            renderer,
            &gathered.background,
            (gathered.sky_ambient.is_some(), shows),
            self.settings.unwrap_or_default().radiance_size,
        );
        let environment = resolved.key.as_ref().and_then(|key| self.skies.map(key));
        let (clear, sky) = clear(
            eye.clear,
            picture == Picture3D::Overlay,
            &resolved.background,
            renderer.clear_color,
        );
        let mut lighting = gathered.lighting;
        lighting.sky = sky;
        if let Some(energy) = gathered.sky_ambient {
            from_sky::light_from_sky(
                &mut lighting,
                (&resolved.background, environment),
                energy,
                eye.clear,
                renderer.clear_color,
            );
        }
        let pictures = decals::pictures(&self.list.decals, sources.textures);
        let scene = Scene3D {
            lighting,
            view,
            instances: &self.list.instances,
            draws: &draws,
            particles: ParticleDraws3D {
                instances: &self.list.particles,
                draws: &particles,
            },
            decals: Decals3D {
                decals: &self.list.decals.decals,
                pictures: &pictures,
                sets: self.list.decals.sets.masks(),
            },
            clear,
            time: sources.time,
            casters: ShadowCasters3D {
                instances: &self.list.casters,
                draws: &caster_draws,
                cascades,
                lamps: LampCasters3D {
                    instances: &self.list.lamp_casters,
                    draws: &lamp_draws,
                    tiles: &lamp_tiles,
                },
            },
            environment,
            overlay: eye.overlay,
            skins: &self.list.skins,
        };
        let look = eye.look;
        match (output, picture) {
            (Some(target), Picture3D::Texture) => renderer.render_3d_texture(target, &scene, &look),
            (Some(target), _) => renderer.render_3d_into(target, &scene, &look, ui),
            (None, _) => renderer.render_3d(&scene, &look, ui),
        }
        if let (Some(asked), Some(target)) = (eye.editor, output) {
            self.picker.after_view(
                renderer,
                target,
                (&view, sources.time),
                (&self.list.instances, &self.list.entities, &self.list.merged),
                (&draws, &self.list.skins),
                &asked.selection,
            );
        }
    }
}
