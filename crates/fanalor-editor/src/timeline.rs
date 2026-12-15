//! The timeline's state, and the preview pose it lays over the scene.
//!
//! **The pose is laid between frames, never inside one.** The scene is drawn
//! before the editor's UI runs, so [`Timeline::pose`] writes the clip's
//! values at the playhead as the editor's last act in a frame, and
//! [`Timeline::lift`] puts the authored values back as its first act in the
//! next. The viewport shows the pose; every panel, the undo history and a
//! save see only what was authored, so scrubbing is never an edit. Unity's
//! preview mode keeps the authored values aside for the same reason; Godot,
//! which writes the pose into the scene, needs a RESET track to undo it.
//! Record mode ([`record`]) is the one exception: while it is on, the pose
//! is laid again for the panels that edit entities, and what they move is
//! keyed instead of authored.
//!
//! A clip's edits have an undo history of their own ([`history`]), and keys
//! a clipboard of their own ([`clipboard`]).
//!
//! A clip read out of a model (`hero.glb#Animation/Walk`) is shown,
//! previewed and copied from, never edited: its file is its exporter's,
//! and an edit could not be saved (Unity shows an imported clip read-only
//! too). Each edit below refuses one, saying so. Its events are the one
//! exception: they are the game's, kept in the model's import settings,
//! and written there ([`import_events`]) — with an undo history of their
//! own, whose undo and redo write the file again.

pub(crate) mod clipboard;
mod history;
pub(crate) mod import_events;
mod record;

use std::collections::{HashMap, HashSet};

use fanalor_assets::AssetPath;
use fanalor_core::egui::{Context, Rect};
use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::parent_of;
use fanalor_scene::keyframes::{target, Property, Value};
use fanalor_scene::{AnimationClip, AnimationClips, AnimationPlayer, ClipEvent};

use crate::euler_hint::EulerHints;
use crate::undo::shortcut::UndoAction;
use clipboard::CopiedKey;
use history::ClipHistory;
use record::Recording;

/// What the timeline remembers between frames.
#[derive(Default)]
pub(crate) struct Timeline {
    /// Seconds: where a key is added, and what the preview shows.
    pub playhead: f32,
    /// Whether the viewport shows the clip at the playhead.
    pub preview: bool,
    /// The selected key, as (track, key) indices into the open clip.
    pub selected: Option<(usize, usize)>,
    /// The selected event, an index into the open clip's events.
    pub event: Option<usize>,
    /// Whether the selected event's popup is open.
    pub event_popup: bool,
    /// Models' clips whose events were edited and are written to their
    /// import settings once the edit settles.
    pub events_due: HashSet<AssetPath>,
    /// Clips edited since they were last saved or reverted.
    pub dirty: HashSet<AssetPath>,
    /// The "add track" row's choices.
    pub new_target: String,
    pub new_property: Option<Property>,
    /// Whether an edit to an entity under the previewing player — a gizmo
    /// move, an inspector field — keys itself at the playhead. Only with
    /// the preview on.
    pub record: bool,
    /// Keys copied, to paste at the playhead.
    pub copied: Vec<CopiedKey>,
    /// Where the panel was drawn last frame, if it was: the undo and
    /// clipboard keys over it are the clip's.
    pub rect: Option<Rect>,
    /// The clip the panel last showed; another one starts it afresh.
    open: Option<AssetPath>,
    /// Each clip's own undo history, by path, from when it was first shown.
    histories: HashMap<AssetPath, ClipHistory>,
    /// Each model's clip's events' undo history, by path, from when it was
    /// first shown.
    event_histories: HashMap<AssetPath, ClipHistory<Vec<ClipEvent>>>,
    /// What the pose covered, to put back.
    covered: Vec<(Entity, Property, Value)>,
    /// The frame being recorded, between the editing panels.
    recording: Option<Recording>,
    /// The Euler angles each rotation key of the open clip was typed as,
    /// by (track, key): a key typed as 180° stays 180°.
    pub key_hints: EulerHints<(usize, usize)>,
}

/// Whether the clip at `path` is read out of a model, saying, if it is,
/// that it cannot be `what` (an edit of it is refused).
fn read_only(clips: &AnimationClips, path: &AssetPath, what: &str) -> bool {
    let imported = clips.is_imported(path);
    if imported {
        log::info!(
            "{} is read out of its model and cannot be {what} here: edit it where the model \
             is made, and export again",
            path.as_str()
        );
    }
    imported
}

/// The entity whose player the timeline shows for `selected`: the selected
/// entity, or the nearest above it whose player names a clip — so selecting
/// an arm keeps its body's clip open, to key the arm in.
pub(crate) fn root(world: &World, selected: Option<Entity>) -> Option<Entity> {
    let mut at = selected?;
    loop {
        let plays = world
            .get::<AnimationPlayer>(at)
            .is_some_and(|p| p.clip.is_some());
        if plays {
            return Some(at);
        }
        at = parent_of(world, at)?;
    }
}

impl Timeline {
    /// Starts showing `clip`, unless it already is: a key selected in one
    /// clip means nothing in another.
    pub fn open(&mut self, clip: &AssetPath) {
        if self.open.as_ref() == Some(clip) {
            return;
        }
        self.open = Some(clip.clone());
        self.selected = None;
        self.event = None;
        self.event_popup = false;
        self.key_hints.clear();
        self.new_target.clear();
        self.new_property = None;
    }

    /// Records the open clip's edits since the last entry as one entry, once
    /// `settled` — nothing held, nothing typed. Starts its history the first
    /// time it is shown.
    pub fn settle(&mut self, path: &AssetPath, clip: &AnimationClip, settled: bool) {
        self.histories
            .entry(path.clone())
            .or_insert_with(|| ClipHistory::new(clip))
            .settle(clip, settled);
    }

    /// Records a model's clip's events' edits since the last entry as one
    /// entry, once `settled`, as [`settle`](Self::settle) does a clip's.
    pub fn settle_events(&mut self, path: &AssetPath, events: &Vec<ClipEvent>, settled: bool) {
        self.event_histories
            .entry(path.clone())
            .or_insert_with(|| ClipHistory::new(events))
            .settle(events, settled);
    }

    /// Writes the events of every model's clip edited — or undone — since
    /// the last write to that model's import settings.
    pub fn write_due_events(&mut self, clips: &mut AnimationClips) {
        for path in std::mem::take(&mut self.events_due) {
            let handle = clips.load(&path);
            let events = clips.get(handle).events.clone();
            match import_events::write(clips, &path, &events) {
                Ok(file) => {
                    log::info!("wrote the events of {} to {}", path.as_str(), file.as_str())
                }
                Err(e) => log::error!("could not write the events of {}: {e}", path.as_str()),
            }
        }
    }

    /// Whether the open clip has an edit to undo, and one to redo — for a
    /// model's clip, an edit of its events.
    pub fn can_undo_redo(&self, path: &AssetPath, clip: &AnimationClip) -> (bool, bool) {
        if let Some(h) = self.event_histories.get(path) {
            return (h.can_undo(&clip.events), h.can_redo());
        }
        self.histories
            .get(path)
            .map_or((false, false), |h| (h.can_undo(clip), h.can_redo()))
    }

    /// Takes back, or puts back, the open clip's last edit. Answers whether
    /// there was one.
    pub fn undo_redo(&mut self, action: UndoAction, clips: &mut AnimationClips) -> bool {
        let Some(path) = self.open.clone() else {
            return false;
        };
        let handle = clips.load(&path);
        let imported = clips.is_imported(&path);
        let clip = clips.get_mut(handle);
        let done = if imported {
            // Only its events are edited here: theirs is the history, and
            // the file is written again once the frame settles.
            self.event_histories
                .get_mut(&path)
                .is_some_and(|history| match action {
                    UndoAction::Undo => history.undo(&mut clip.events),
                    UndoAction::Redo => history.redo(&mut clip.events),
                })
        } else {
            self.histories
                .get_mut(&path)
                .is_some_and(|history| match action {
                    UndoAction::Undo => history.undo(clip),
                    UndoAction::Redo => history.redo(clip),
                })
        };
        if done {
            if imported {
                self.events_due.insert(path.clone());
            } else {
                self.dirty.insert(path);
            }
            let gone = self
                .selected
                .is_some_and(|(t, k)| clip.tracks.get(t).is_none_or(|track| k >= track.keys.len()));
            if gone {
                self.selected = None;
            }
            if self.event.is_some_and(|e| e >= clip.events.len()) {
                self.event = None;
                self.event_popup = false;
            }
        } else {
            log::info!(
                "nothing to {} in {}",
                match action {
                    UndoAction::Undo => "undo",
                    UndoAction::Redo => "redo",
                },
                path.as_str()
            );
        }
        done
    }

    /// Whether the undo and clipboard keys are the clip's: the pointer is
    /// over the panel — or, for undo, record is on, every edit then being
    /// a key.
    pub fn has_keys(&self, ctx: &Context, undo: bool) -> bool {
        let over = self
            .rect
            .zip(ctx.pointer_hover_pos())
            .is_some_and(|(rect, at)| rect.contains(at));
        self.rect.is_some() && (over || (undo && self.record && self.preview))
    }

    /// Puts back the authored values the last pose covered. The first thing
    /// the editor does in a frame.
    pub fn lift(&mut self, world: &mut World) {
        // In reverse, so a property two tracks cover ends on the value read
        // before either wrote.
        for (entity, property, value) in self.covered.drain(..).rev() {
            property.write(world, entity, value);
        }
    }

    /// Lays the clip `root` plays, at the playhead, over the scene — if the
    /// preview is on. The last thing the editor does in a frame.
    pub fn pose(&mut self, world: &mut World, clips: &mut AnimationClips, root: Option<Entity>) {
        if !self.preview {
            return;
        }
        let Some(root) = root else {
            return;
        };
        let Some(path) = world
            .get::<AnimationPlayer>(root)
            .and_then(|p| p.clip.clone())
        else {
            return;
        };
        let handle = clips.load(&path);
        let clip = clips.get(handle);
        // Every value read before any is written, so two tracks on one
        // property both remember the authored one.
        for track in &clip.tracks {
            let Some(entity) = target::resolve(world, root, &track.target) else {
                continue;
            };
            if let Some(value) = track.property.read(world, entity) {
                self.covered.push((entity, track.property, value));
            }
        }
        clip.apply(world, root, self.playhead);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_render::glam::Vec2;
    use fanalor_scene::keyframes::Track;
    use fanalor_scene::Transform2D;

    #[test]
    fn a_pose_is_lifted_back_to_what_was_authored() {
        // Never read from: the clip is made in memory.
        let mut clips = AnimationClips::new("no-such-root");
        let path = AssetPath::new("a.anim.ron").expect("valid");
        let handle = clips.load(&path);
        let mut track = Track::new("", Property::Translation2D);
        track.set_key(0.0, Value::Vec2(Vec2::ZERO));
        track.set_key(1.0, Value::Vec2(Vec2::new(4.0, 0.0)));
        clips.get_mut(handle).tracks = vec![track.clone(), track];

        let mut world = World::new();
        let entity = world.spawn();
        world.insert(entity, Transform2D::from_translation(Vec2::new(1.0, 1.0)));
        world.insert(entity, AnimationPlayer::new(path));
        let at = |world: &World| world.get::<Transform2D>(entity).expect("t").translation;

        let mut timeline = Timeline {
            playhead: 0.5,
            ..Timeline::default()
        };
        timeline.pose(&mut world, &mut clips, Some(entity));
        assert_eq!(at(&world), Vec2::new(1.0, 1.0), "no preview, no pose");

        timeline.preview = true;
        timeline.pose(&mut world, &mut clips, Some(entity));
        assert_eq!(at(&world), Vec2::new(2.0, 0.0));
        timeline.lift(&mut world);
        assert_eq!(at(&world), Vec2::new(1.0, 1.0));
        timeline.lift(&mut world);
        assert_eq!(at(&world), Vec2::new(1.0, 1.0), "lifting twice is once");
    }
}
