//! The animation player: which clip, whether it plays, and how fast.

use fanalor_assets::{AnimationLabel, AssetPath};
use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_scene::{AnimationClips, AnimationPlayer, PrefabInstance, Transform2D, Transform3D};

use super::active;
use super::path_field::{self, PathEdit};

/// The player's rows, or the button that gives the entity one.
///
/// Absent by default, like the sprite's flipbook: most entities do not
/// move on their own, and a component every one carried would be in every
/// scene file for nothing.
pub(super) fn show(
    ui: &mut Ui,
    world: &mut World,
    clips: &mut AnimationClips,
    entity: Entity,
) -> Option<&'static str> {
    if world.get::<AnimationPlayer>(entity).is_none() {
        // Anything placed can be animated: every property moves an entity
        // with a transform, of either dimension, or something drawn on one.
        if world.get::<Transform2D>(entity).is_none() && world.get::<Transform3D>(entity).is_none()
        {
            return None;
        }
        ui.separator();
        return ui.button("Add animation player").clicked().then(|| {
            world.insert(entity, AnimationPlayer::default());
            "Add animation player"
        });
    }
    let model = model_of(world, entity);
    let player = world
        .get_mut::<AnimationPlayer>(entity)
        .expect("the component is there: it was just tested for");

    ui.separator();
    ui.label(RichText::new("Animation player").strong())
        .on_hover_text(
            "plays a clip — a .anim.ron, or a model's animation — on this entity and the \
             children it names",
        );
    let mut claim = clip_ui(ui, player);
    if let Some(model) = model.or_else(|| {
        player
            .clip
            .as_ref()
            .and_then(AnimationLabel::split)
            .map(|(model, _)| model)
    }) {
        claim = claim.or(model_clip_ui(ui, player, clips, &model));
    }

    egui::Grid::new("animation_player")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("speed")
                .on_hover_text("negative plays it backwards");
            claim = claim.or(active(
                &ui.add(
                    DragValue::new(&mut player.speed)
                        .speed(0.01)
                        .range(-10.0..=10.0),
                ),
                "Set animation speed",
            ));
            ui.end_row();

            ui.label("playing");
            ui.horizontal(|ui| {
                if ui.checkbox(&mut player.playing, "").changed() {
                    claim = claim.or(Some("Play animation"));
                }
                // A clip that does not loop turns itself off at its end.
                if ui.button("Restart").clicked() {
                    player.restart();
                    claim = claim.or(Some("Restart animation"));
                }
                ui.label(RichText::new(format!("{:.2}s", player.time())).weak());
            });
            ui.end_row();
        });
    claim
}

/// The model `entity` is the instance root of, if it is one.
fn model_of(world: &World, entity: Entity) -> Option<AssetPath> {
    world
        .get::<PrefabInstance>(entity)
        .map(|instance| instance.source.clone())
        .filter(|source| fanalor_assets::watch::is_model(source.as_str()))
}

/// A menu of `model`'s animations, by name where they have one: what a
/// model instance's root plays.
fn model_clip_ui(
    ui: &mut Ui,
    player: &mut AnimationPlayer,
    clips: &mut AnimationClips,
    model: &AssetPath,
) -> Option<&'static str> {
    let (root, importer) = clips.importer_mut();
    let animations = importer.read_animations_of(root, model);
    if animations.is_empty() {
        return None;
    }
    let label = |path: &AssetPath| {
        AnimationLabel::split(path).map_or_else(|| path.as_str().to_owned(), |(_, l)| l.to_string())
    };
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.label("animation");
        egui::ComboBox::from_id_salt("model_animation")
            .selected_text(player.clip.as_ref().map(label).unwrap_or_default())
            .show_ui(ui, |ui| {
                for path in &animations {
                    let on = player.clip.as_ref() == Some(path);
                    if ui.selectable_label(on, label(path)).clicked() && !on {
                        chosen = Some(path.clone());
                    }
                }
            })
            .response
            .on_hover_text(format!("the animations in {}", model.as_str()));
    });
    let path = chosen?;
    player.play(path);
    Some("Set animation clip")
}

/// The clip's path: typed, or dropped from the browser. Only a
/// `.anim.ron` or a model's animation (`hero.glb#Animation/Walk`) is
/// taken — any other file would read as an empty clip and the player
/// would hold still without saying why.
fn clip_ui(ui: &mut Ui, player: &mut AnimationPlayer) -> Option<&'static str> {
    let committed = player
        .clip
        .as_ref()
        .map(AssetPath::as_str)
        .unwrap_or("")
        .to_owned();
    let path = match path_field::show(ui, "anim_clip", "path/to/clip.anim.ron", &committed)? {
        PathEdit::Cleared => None,
        PathEdit::Set(path)
            if fanalor_assets::watch::is_animation(path.as_str())
                || AnimationLabel::is_animation(&path) =>
        {
            Some(path)
        }
        PathEdit::Set(path) => {
            log::warn!(
                "{} is not an animation clip (*.anim.ron, or model.glb#Animation0)",
                path.as_str()
            );
            return None;
        }
    };
    match path {
        Some(path) => player.play(path),
        None => player.clip = None,
    }
    Some("Set animation clip")
}
