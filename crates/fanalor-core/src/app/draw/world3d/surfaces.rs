//! The frame's surface materials on the GPU: one per material handle the
//! draw list names, one per sprite surface, and the default white
//! standard, each remade when its material — its numbers, its shader, its
//! uniforms — or one of its textures changes.

use std::collections::HashMap;

use fanalor_assets::{Handle, Material, Materials, SurfaceSource, SurfaceTexturePaths, Textures};
use fanalor_render::render3d::{
    CustomImage, StandardSurface, SurfaceMaterial3D, SurfaceTextures, CUSTOM_TEXTURES,
    MAX_CUSTOM_TEXTURES,
};
use fanalor_render::{Renderer, Texture};
use fanalor_scene::draw3d::{DrawSurface3D, SpriteSurface3D};
use fanalor_scene::Draw3D;

/// How many shots — [`Surfaces::prepare`] calls, one a 3D view drawn —
/// a sprite surface is kept through unused before it is dropped: a frame
/// an animation left, a texture no sprite shows any more. Some seconds of
/// shots; one coming back is made again.
const SPRITE_KEPT_FOR: u64 = 600;

/// How many shots apart the unused sprite surfaces are looked over, and
/// those that would be remade anyway dropped early: each holds the texture
/// it was made of, one reloaded since or a set of levels let go.
const SPRITE_SWEPT_EVERY: u64 = 30;

/// What the 3D draws bind as group 1, kept from frame to frame.
#[derive(Debug, Default)]
pub(in crate::app) struct Surfaces {
    /// The default white standard: a mesh with no material, or one whose
    /// material cannot be drawn.
    default: Option<SurfaceMaterial3D>,
    /// By material handle. `Materials` never removes, so this is bounded
    /// by the materials a session loads.
    by_material: HashMap<Handle<Material>, SurfaceMaterial3D>,
    /// By sprite surface, with the shot that last used it.
    by_sprite: HashMap<SpriteSurface3D, (SurfaceMaterial3D, u64)>,
    /// How many shots have been prepared: what a sprite surface's age is
    /// counted in.
    shots: u64,
}

impl Surfaces {
    /// Makes, or remakes when stale, the GPU material of every draw in
    /// one shot's `lists` — its view's draws and its shadow casters': the
    /// surface `materials` holds for its handle, with the images
    /// `textures` holds for its paths. Called once a shot, which is what
    /// a sprite surface's age is counted in.
    pub fn prepare(
        &mut self,
        renderer: &mut Renderer,
        materials: Option<&Materials>,
        textures: &Textures,
        lists: &[&[Draw3D]],
    ) {
        if self.default.is_none() {
            self.default =
                Some(renderer.surface_material(&StandardSurface::DEFAULT, &SurfaceTextures::NONE));
        }
        self.prepare_sprites(renderer, textures, lists);
        let Some(materials) = materials else {
            return;
        };
        let handles = lists
            .iter()
            .flat_map(|draws| draws.iter())
            .filter_map(|d| d.material.material());
        for handle in handles {
            let Some(source) = materials.get(handle).and_then(Material::surface) else {
                continue;
            };
            let images = images(textures, &source.textures);
            let layouts = renderer.surface_layouts().clone();
            let custom = source.custom.as_ref().map(|c| c.shading());
            let current = self.by_material.get(&handle).is_some_and(|gpu| {
                gpu.is_current_with_more(
                    &layouts,
                    &source.standard,
                    &images.first,
                    &images.more,
                    custom.as_ref(),
                )
            });
            if !current {
                let gpu = gpu_material(renderer, source, &images);
                self.by_material.insert(handle, gpu);
            }
        }
    }

    /// Makes, or remakes when its image changed, the GPU material of every
    /// sprite surface in `lists`, and drops those unused for
    /// [`SPRITE_KEPT_FOR`] shots.
    fn prepare_sprites(
        &mut self,
        renderer: &mut Renderer,
        textures: &Textures,
        lists: &[&[Draw3D]],
    ) {
        self.shots += 1;
        let now = self.shots;
        let layouts = renderer.clamped_surface_layouts().clone();
        for draw in lists.iter().flat_map(|draws| draws.iter()) {
            let DrawSurface3D::Sprite(sprite) = draw.material else {
                continue;
            };
            let surface = sprite.standard();
            with_image(&sprite, textures, |images| {
                match self.by_sprite.get_mut(&sprite) {
                    Some((gpu, used)) if gpu.is_current(&layouts, &surface, images, None) => {
                        *used = now;
                    }
                    _ => {
                        let gpu = renderer.clamped_surface_material(&surface, images);
                        self.by_sprite.insert(sprite, (gpu, now));
                    }
                }
            });
        }
        if now.is_multiple_of(SPRITE_SWEPT_EVERY) {
            self.by_sprite.retain(|sprite, (gpu, used)| {
                let (surface, unused) = (sprite.standard(), now - *used);
                unused < SPRITE_SWEPT_EVERY
                    || unused < SPRITE_KEPT_FOR
                        && with_image(sprite, textures, |images| {
                            gpu.is_current(&layouts, &surface, images, None)
                        })
            });
        }
    }

    /// The GPU material `surface` draws with: its own when prepared, the
    /// default otherwise. `None` only before the first
    /// [`prepare`](Self::prepare).
    pub fn get(&self, surface: DrawSurface3D) -> Option<&SurfaceMaterial3D> {
        match surface {
            DrawSurface3D::Default => None,
            DrawSurface3D::Material(handle) => self.by_material.get(&handle),
            DrawSurface3D::Sprite(sprite) => self.by_sprite.get(&sprite).map(|(gpu, _)| gpu),
        }
        .or(self.default.as_ref())
    }
}

/// Calls `then` with the image `sprite` shows as its surface samples it. A
/// frame of a sheet is drawn from the sheet alone: in its smaller levels,
/// made for a sprite showing it whole, the frames beside this one are mixed
/// in.
fn with_image<R>(
    sprite: &SpriteSurface3D,
    textures: &Textures,
    then: impl FnOnce(&SurfaceTextures<'_>) -> R,
) -> R {
    let image = sprite.texture.and_then(|t| textures.try_get(t));
    let sheet = image.filter(|_| !sprite.is_whole()).map(Texture::one_level);
    then(&SurfaceTextures {
        base_color: sheet.as_ref().or(image),
        ..SurfaceTextures::NONE
    })
}

/// The images of one surface material, as a [`SurfaceMaterial3D`] takes them.
pub(in crate::app) struct SurfaceImages<'a> {
    /// The standard five and the first four of its own.
    pub first: SurfaceTextures<'a>,
    /// Its own after those, in the order its shader names them.
    pub more: [Option<CustomImage<'a>>; MAX_CUSTOM_TEXTURES - CUSTOM_TEXTURES],
}

/// `source` with `images`, made for `renderer`: through its own shader
/// and uniforms when it is a custom surface, the standard's otherwise.
pub(in crate::app) fn gpu_material(
    renderer: &mut Renderer,
    source: &SurfaceSource,
    images: &SurfaceImages<'_>,
) -> SurfaceMaterial3D {
    let custom = source.custom.as_ref().map(|c| c.shading());
    renderer.custom_surface_material_with_more(
        &source.standard,
        &images.first,
        &images.more,
        custom.as_ref(),
    )
}

/// The images `paths` names, as loaded in `textures`: a slot whose image
/// is not loaded yet is empty (white). A render texture is its camera's
/// picture — 2D on a 3D surface — drawn earlier in the frame by the
/// producer-first order, its view remade when it is resized. A data slot
/// (metallic-roughness, normal, occlusion) whose file would not load is
/// empty too — the checker's pixels as normals would be nonsense — while
/// a colour slot shows the checker, as a sprite's missing image does.
pub(in crate::app) fn images<'a>(
    textures: &'a Textures,
    paths: &SurfaceTexturePaths,
) -> SurfaceImages<'a> {
    let loaded = |path: &Option<fanalor_assets::AssetPath>| textures.by_path_handle(path.as_ref()?);
    let colour = |path: &Option<fanalor_assets::AssetPath>| textures.try_get(loaded(path)?);
    let data = |path: &Option<fanalor_assets::AssetPath>| {
        let handle = loaded(path)?;
        if textures.is_broken(handle) {
            return None;
        }
        textures.try_get(handle)
    };
    let mut custom = [None; CUSTOM_TEXTURES];
    let mut more = [None; MAX_CUSTOM_TEXTURES - CUSTOM_TEXTURES];
    for (slot, texture) in custom.iter_mut().chain(&mut more).zip(&paths.custom) {
        let path = texture.path.clone();
        let image = match texture.space {
            fanalor_render::render3d::TextureSpace::Color => colour(&path),
            fanalor_render::render3d::TextureSpace::Data => data(&path),
        };
        *slot = image.map(|texture_image| CustomImage {
            texture: texture_image,
            space: texture.space,
        });
    }
    let first = SurfaceTextures {
        base_color: colour(&paths.base_color),
        metallic_roughness: data(&paths.metallic_roughness),
        normal: data(&paths.normal),
        occlusion: data(&paths.occlusion),
        emissive: colour(&paths.emissive),
        custom,
    };
    SurfaceImages { first, more }
}
