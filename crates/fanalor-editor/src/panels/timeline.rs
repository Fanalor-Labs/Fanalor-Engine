//! Bottom panel: the clip the selected entity's animation player plays —
//! its tracks, their keys on a time strip, the playhead, and Save.
//!
//! Shown while editing, for a primary selection with a player naming a
//! clip — or under one, so a child selected keeps its body's clip open. A
//! clip is an asset, not the scene: its edits are not in the scene's undo
//! history but in its own, and held in the store — played at once by every
//! player of it — until Save writes them or Revert reads the file back.
//! Unity's Animation window, cut to keys and eases.
//!
//! A clip read out of a model is shown read-only: its keys can be looked
//! at, previewed and copied — into a `.anim.ron` — but nothing that would
//! change it is offered, and a field moved changes a copy dropped at once.
//! Its events are the exception: the game's, not the model's, they are
//! edited and written to the model's import settings once the edit settles
//! (not an undo entry, as a save of the import settings is not).

mod add_track;
mod event_popup;
mod events;
mod header;
mod key;
mod ruler;
mod strip;
mod tools;

use fanalor_core::egui::{self, Ui};
use fanalor_core::UiFrame;
use fanalor_scene::{AnimationClips, AnimationPlayer};

use crate::editor::Editor;
use crate::play::PlayState;
use crate::timeline::{import_events, Timeline};

pub fn show(editor: &mut Editor, ui: &mut Ui, frame: &mut UiFrame<'_>) {
    // Not shown, unless it is shown below: its keys are the scene's again.
    editor.timeline.rect = None;
    if editor.play.state() != PlayState::Editing {
        return;
    }
    let selected = editor.selection.live_primary(frame.world);
    let Some(root) = crate::timeline::root(frame.world, selected) else {
        return;
    };
    let Some(path) = frame
        .world
        .get::<AnimationPlayer>(root)
        .and_then(|player| player.clip.clone())
    else {
        return;
    };
    let timeline = &mut editor.timeline;
    timeline.open(&path);
    let handle = frame.animation_clips.load(&path);
    let imported = frame.animation_clips.is_imported(&path);

    let shown = egui::Panel::bottom("timeline")
        .resizable(true)
        .default_size(190.0)
        .show(ui, |ui| {
            header::show(ui, timeline, frame, &path, handle, imported);
            tools::show(ui, timeline, frame.animation_clips, &path, imported);
            ui.separator();
            let mut copy = imported.then(|| frame.animation_clips.get(handle).clone());
            let clip = match copy.as_mut() {
                Some(copy) => copy,
                None => frame.animation_clips.get_mut(handle),
            };
            let mut changed = false;
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    changed |= strip::show(ui, timeline, frame.world, root, clip);
                    ui.separator();
                    changed |= key::show(ui, timeline, clip);
                    changed |= add_track::show(ui, timeline, frame.world, root, clip);
                });
            if changed && !imported {
                timeline.dirty.insert(path.clone());
            }
            // Of a copy, only the events are kept: into the store at once,
            // so they fire as edited, and into the file once settled.
            if let Some(copy) = copy {
                let stored = frame.animation_clips.get_mut(handle);
                if copy.events != stored.events {
                    stored.events = copy.events;
                    timeline.events_due.insert(path.clone());
                }
            }
            // One entry per gesture: once nothing is held or typed.
            let settled =
                !ui.input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input();
            if !imported {
                timeline.settle(&path, frame.animation_clips.get(handle), settled);
            }
            if settled {
                write_events(timeline, frame.animation_clips);
            }
        });
    timeline.rect = Some(shown.response.rect);
}

/// Writes the events of every model's clip edited since the last write to
/// that model's import settings.
fn write_events(timeline: &mut Timeline, clips: &mut AnimationClips) {
    for path in std::mem::take(&mut timeline.events_due) {
        let handle = clips.load(&path);
        let events = clips.get(handle).events.clone();
        match import_events::write(clips, &path, &events) {
            Ok(file) => log::info!("wrote the events of {} to {}", path.as_str(), file.as_str()),
            Err(e) => log::error!("could not write the events of {}: {e}", path.as_str()),
        }
    }
}
