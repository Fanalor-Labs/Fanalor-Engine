//! Saying once that a listener or a source is somewhere no number reaches.
//!
//! A transform that went NaN or infinite — a division by zero in a game's
//! movement, a collapsed parent — leaves its sound silent and centred
//! ([`spatial`](fanalor_audio::spatial), [`spatial3d`](fanalor_audio::spatial3d)):
//! the right sound for a place that is not one, and no error. Without a line
//! in the log, that is a sound that vanished for no reason anyone can see.
//! So each is said once, as a mesh whose transform is not finite is
//! (`draw3d/cull.rs`), and forgotten once it is finite again, so a second
//! fault is said too.

use std::collections::HashSet;

use fanalor_ecs::Entity;
use fanalor_scene::hierarchy::Dimension;
use fanalor_scene::AudioSource;

use super::mix::{positional, Ears, Place};
use super::slot;

/// What has been said to be not finite and still is.
#[derive(Debug, Default)]
pub(super) struct NotFinite {
    /// Whether each dimension's active listener has been said to be not
    /// finite, by [`slot`]. Cleared when it is finite again, or gone.
    pub(super) listeners: [bool; 2],
    /// The sources whose place has been said to be not finite. One leaves
    /// when it is finite again, when it stops sounding, and when the world
    /// stops.
    pub(super) sources: HashSet<Entity>,
}

impl NotFinite {
    /// Says once per dimension that its listener's frame is not finite.
    pub(super) fn listeners(&mut self, ears: &Ears) {
        for dimension in [Dimension::D2, Dimension::D3] {
            let warned = &mut self.listeners[slot(dimension)];
            if !ears.not_finite(dimension) {
                *warned = false;
            } else if !*warned {
                let name = name(dimension);
                log::warn!(
                    "the active {name} audio listener's transform is not finite; its positional \
                     {name} sources are silent"
                );
                *warned = true;
            }
        }
    }

    /// Says once that `entity`'s `source`, at `at`, is not finite — only
    /// when that silences it: a source of range zero is heard wherever it is.
    pub(super) fn source(&mut self, entity: Entity, source: &AudioSource, at: Place) {
        if at.is_finite() || !positional(source) {
            self.sources.remove(&entity);
        } else if self.sources.insert(entity) {
            let name = name(at.dimension());
            log::warn!("{entity:?}'s {name} transform is not finite; its sound is silent");
        }
    }

    /// Forgets `entity`, which no longer sounds.
    pub(super) fn forget(&mut self, entity: Entity) {
        self.sources.remove(&entity);
    }

    /// Forgets every source: the world stopped.
    pub(super) fn clear_sources(&mut self) {
        self.sources.clear();
    }
}

/// `dimension` as the log says it.
pub(super) fn name(dimension: Dimension) -> &'static str {
    match dimension {
        Dimension::D2 => "2D",
        Dimension::D3 => "3D",
    }
}
