//! A 3D emitter's preview, presets, rate, life, motion, shape and look:
//! the order an effect is built in, as the 2D emitter's.

mod drawing;
mod emission;
mod motion;

use fanalor_assets::{AssetPath, Atlases};
use fanalor_core::egui::{RichText, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_scene::particles3d::presets::Preset3D;
use fanalor_scene::ParticleEmitter3D;

use super::flipbook_edit;
use super::particles::over_life::{self, OverLife};
use super::particles::preview::{self, Control};
use super::path_field::{self, PathEdit};

/// What an edit of any of its plain fields is called.
const EDIT: &str = "Edit particles";

/// The emitter's section; a preset picked is left to the caller, which
/// applies it to every selected emitter ([`apply_preset`]).
pub(super) fn show(
    ui: &mut Ui,
    emitter: &mut ParticleEmitter3D,
    atlases: &mut Atlases,
) -> (Option<&'static str>, Option<Preset3D>) {
    ui.label(RichText::new(ParticleEmitter3D::NAME).strong());
    let used = preview::show(
        ui,
        Preset3D::ALL.map(|preset| (preset, preset.label(), preset.about())),
        "start from fire, smoke, dust or sparks; the texture stays",
    );
    let preset = match used {
        Some(Control::Restart) => {
            emitter.restart();
            None
        }
        Some(Control::Burst(count)) => {
            emitter.burst(count);
            None
        }
        Some(Control::Preset(preset)) => Some(preset),
        None => None,
    };
    let mut claim = motion::show(ui, emitter);
    ui.separator();
    claim = claim.or(emission::show(ui, emitter));
    ui.separator();
    claim = claim.or(texture(ui, emitter));
    claim = claim.or(over_life::show(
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
    ));
    claim = claim.or(flipbook_edit::show(
        ui,
        ParticleEmitter3D::NAME,
        &mut emitter.flipbook,
        atlases,
    ));
    ui.separator();
    claim = claim.or(drawing::show(ui, emitter));
    (claim, preset)
}

/// `preset` applied to `entity`'s own emitter — its texture and flipbook
/// kept; whether it has one.
pub(super) fn apply_preset(world: &mut World, entity: Entity, preset: Preset3D) -> bool {
    match world.get_mut::<ParticleEmitter3D>(entity) {
        Some(emitter) => {
            *emitter = preset.apply(emitter);
            true
        }
        None => false,
    }
}

/// The image every particle draws, by path: the frame loads it.
fn texture(ui: &mut Ui, emitter: &mut ParticleEmitter3D) -> Option<&'static str> {
    ui.label("texture")
        .on_hover_text("none is a soft round dot, full in the middle and nothing at the edge");
    let committed = emitter
        .texture
        .as_ref()
        .map(AssetPath::as_str)
        .unwrap_or("")
        .to_owned();
    match path_field::show(ui, "particle3d_texture", "path/to/texture.png", &committed)? {
        PathEdit::Cleared if emitter.texture.is_none() => return None,
        PathEdit::Cleared => emitter.texture = None,
        PathEdit::Set(path) => emitter.texture = Some(path),
    }
    Some("Set texture")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preset_is_applied_to_each_emitter_keeping_its_own_texture() {
        let mut world = World::new();
        let (here, there, nothing) = (world.spawn(), world.spawn(), world.spawn());
        for (entity, path) in [(here, "smoke.png"), (there, "spark.png")] {
            world.insert(
                entity,
                ParticleEmitter3D {
                    texture: AssetPath::new(path).ok(),
                    ..ParticleEmitter3D::default()
                },
            );
            assert!(apply_preset(&mut world, entity, Preset3D::Fire));
        }
        assert!(!apply_preset(&mut world, nothing, Preset3D::Fire));
        for (entity, path) in [(here, "smoke.png"), (there, "spark.png")] {
            let emitter = world.get::<ParticleEmitter3D>(entity).expect("an emitter");
            assert_eq!(emitter.texture.as_ref().map(AssetPath::as_str), Some(path));
            assert_eq!(emitter.rate, Preset3D::Fire.emitter().rate);
        }
    }
}
