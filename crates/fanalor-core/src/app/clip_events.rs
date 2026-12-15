//! The events the frame's clips fired: kept for the next frame's tick
//! (`Tick::clip_events`), and their sounds played where they say.
//!
//! Clips advance after the tick (`update.rs`), so what they fire is read
//! in the next frame's — Unity's Animation Events run in the frame after
//! the animation's evaluation too. Each event reaches exactly one tick:
//! the list is handed to the frame's tick, then emptied, then the frame's
//! own clips fill it again. A frame whose simulation is off runs no tick
//! and advances no clip, so it empties the list and fills nothing.
//!
//! The sounds are played as the clips fire them, the frame they cross —
//! a footstep heard with the foot drawn down — by core, at the target, as
//! `TickAudio::play_at` plays one: no game code is needed for them.

use std::collections::HashSet;

use fanalor_assets::AssetPath;
use fanalor_audio::PlayParams;
use fanalor_scene::keyframes::{ClipEventFired, FiredEvents};

use crate::app::App;

/// What the frame's clips fired, and which of their sound targets were
/// said to be missing.
#[derive(Debug, Default)]
pub(super) struct ClipEvents {
    /// What the last frame's clips fired: the next tick's.
    pub(super) fired: FiredEvents,
    /// Each (clip, target) whose sound's target was not found, said once.
    said_missing: HashSet<(AssetPath, String)>,
    /// Each clip whose event names a sound with no file, said once.
    said_silent: HashSet<AssetPath>,
}

impl App {
    /// The events the last frame's clips fired: what the next frame's tick
    /// is handed as `clip_events`.
    pub fn clip_events(&self) -> &[ClipEventFired] {
        &self.clip_events.fired.events
    }

    /// Forgets what the clips fired: after the tick that was handed it.
    pub(super) fn clear_clip_events(&mut self) {
        self.clip_events.fired.clear();
    }

    /// Plays the sounds of the events the clips just fired, each at its
    /// target — or at its player, said once, when no entity has the
    /// target's path. A sound naming no file plays nothing, said once per
    /// clip. With no sound store yet (before the window) nothing plays.
    pub(super) fn play_clip_sounds(&mut self) {
        let events = &mut self.clip_events;
        if events.fired.sounds.is_empty() {
            return;
        }
        let Some(clips) = self.clips.as_mut() else {
            return;
        };
        for due in &events.fired.sounds {
            let Some(path) = &due.sound.clip else {
                if events.said_silent.insert(due.clip.clone()) {
                    log::warn!(
                        "{}: an event's sound names no file; it plays nothing",
                        due.clip.as_str()
                    );
                }
                continue;
            };
            let at = due.at.unwrap_or_else(|| {
                if events
                    .said_missing
                    .insert((due.clip.clone(), due.target.clone()))
                {
                    log::warn!(
                        "{}: no entity `{}` under the player for an event's sound; it plays at \
                         the player",
                        due.clip.as_str(),
                        due.target
                    );
                }
                due.player
            });
            let handle = clips.load(path);
            let params = PlayParams {
                volume: due.sound.volume,
                bus: self.audio.buses_mut().id(&due.sound.bus),
                ..PlayParams::default()
            };
            self.scene_audio.shots.play(
                &mut self.audio,
                &self.world,
                at,
                clips.try_get(handle),
                due.sound.range,
                params,
            );
        }
    }
}
