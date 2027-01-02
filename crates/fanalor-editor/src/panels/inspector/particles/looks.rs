//! What a particle looks like: the image it draws, and its size, colour
//! and spin over its life.

use fanalor_assets::{AssetPath, Textures};
use fanalor_core::egui::Ui;
use fanalor_render::wgpu;
use fanalor_scene::ParticleEmitter2D;

use super::super::path_field::{self, PathEdit};
use super::over_life::{self, OverLife};

pub(super) fn show(
    ui: &mut Ui,
    emitter: &mut ParticleEmitter2D,
    textures: &mut Textures,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Option<&'static str> {
    let claim = texture(ui, emitter, textures, device, queue);
    claim.or(over_life::show(
        ui,
        OverLife {
            size: &mut emitter.size,
            size_curve: &mut emitter.size_curve,
            speed_curve: &mut emitter.speed_curve,
            color_start: &mut emitter.color_start,
            color_end: &mut emitter.color_end,
            gradient: &mut emitter.gradient,
            alpha_curve: &mut emitter.alpha_curve,
            rotation: &mut emitter.rotation,
            angular_velocity: &mut emitter.angular_velocity,
        },
    ))
}

/// The image every particle draws, by path.
fn texture(
    ui: &mut Ui,
    emitter: &mut ParticleEmitter2D,
    textures: &mut Textures,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Option<&'static str> {
    ui.label("texture");
    let committed = emitter
        .texture
        .as_ref()
        .map(AssetPath::as_str)
        .unwrap_or("")
        .to_owned();
    let path = match path_field::show(ui, "particle_texture", "path/to/texture.png", &committed)? {
        PathEdit::Cleared => None,
        PathEdit::Set(path) => Some(path),
    };
    emitter.set_texture(path, textures, device, queue);
    Some("Set texture")
}
