//! The pictures the frame's emitters show, bound for the 3D pass: one per
//! texture and way of showing it, remade when the texture changes.

use std::collections::HashMap;

use fanalor_assets::{Handle, Textures};
use fanalor_render::render3d::ParticlePicture3D;
use fanalor_render::{wgpu, Renderer, Texture};
use fanalor_scene::draw3d::EmitterDraw3D;

/// How many shots one is kept through unused, and how many apart they are
/// looked over: a sprite surface's
/// ([`Surfaces`](super::surfaces::Surfaces)), for the same reasons — each
/// holds the texture it was made of.
const KEPT_FOR: u64 = 600;
const SWEPT_EVERY: u64 = 30;

/// An image, and whether it is shown whole.
type Shown = (Handle<Texture>, bool);

/// What the emitters' draws bind, kept from frame to frame.
#[derive(Debug, Default)]
pub(super) struct ParticlePictures {
    /// With the shot that last used it.
    by_image: HashMap<Shown, (ParticlePicture3D, u64)>,
    shots: u64,
}

impl ParticlePictures {
    /// Makes, or remakes when stale, the picture of each of one shot's
    /// `draws`, and drops those long unused. Nothing for a shot with no
    /// emitter while none is kept.
    pub fn prepare(
        &mut self,
        renderer: &mut Renderer,
        textures: &Textures,
        draws: &[EmitterDraw3D],
    ) {
        if draws.is_empty() && self.by_image.is_empty() {
            return;
        }
        self.shots += 1;
        let now = self.shots;
        let layouts = renderer.clamped_surface_layouts().clone();
        for draw in draws {
            let Some(handle) = draw.texture else {
                continue;
            };
            let Some(texture) = textures.try_get(handle) else {
                continue;
            };
            match self.by_image.get_mut(&(handle, draw.whole)) {
                Some((picture, used)) if picture.is_current(&layouts, texture, draw.whole) => {
                    *used = now;
                }
                _ => {
                    let picture = renderer.particle_picture(texture, draw.whole);
                    self.by_image.insert((handle, draw.whole), (picture, now));
                }
            }
        }
        if now.is_multiple_of(SWEPT_EVERY) {
            self.by_image.retain(|&(handle, whole), (picture, used)| {
                let unused = now - *used;
                unused < SWEPT_EVERY
                    || unused < KEPT_FOR
                        && textures
                            .try_get(handle)
                            .is_some_and(|texture| picture.is_current(&layouts, texture, whole))
            });
        }
    }

    /// What `draw` binds: its picture, or `white` for the soft dot.
    pub fn get<'a>(
        &'a self,
        draw: &EmitterDraw3D,
        white: &'a wgpu::BindGroup,
    ) -> &'a wgpu::BindGroup {
        draw.texture
            .and_then(|texture| self.by_image.get(&(texture, draw.whole)))
            .map_or(white, |(picture, _)| picture.bind_group())
    }
}
