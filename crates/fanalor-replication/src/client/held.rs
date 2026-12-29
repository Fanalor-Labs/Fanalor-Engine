//! What the server says of the predicted entity, kept off the world until
//! a step can bring it up to now.
//!
//! A snapshot says how the entity was a round trip ago. Written as it
//! comes, a frame drawn before the next fixed step — any screen quicker
//! than the step has them — would show that past: a blow back at its
//! beginning, for a frame. So what comes waits for the step, which puts it
//! on and replays the inputs since ([`Prediction`](crate::Prediction)).
//!
//! Where no step comes for it — the game stopped predicting, or is paused
//! — it is written as it is after [`PATIENCE`]: the newest there is.

use std::time::Duration;

use fanalor_ecs::World;
use fanalor_scene::{ComponentRegistry, ReplicatedComponent};

use super::{Correction, ReplicationClient};
use crate::wire::NetId;

/// How long what came waits for a step to take it: many steps of any game,
/// and short enough for a game that stopped predicting not to see it late.
const PATIENCE: Duration = Duration::from_millis(250);

/// The components of the predicted entity whose newest value, or absence,
/// is not in the world yet: by server index, the value being the mirror's.
#[derive(Debug, Default)]
pub(super) struct Held {
    id: Option<NetId>,
    components: Vec<usize>,
    /// When a step last asked for a correction, whether or not there was
    /// one.
    asked: Duration,
}

impl Held {
    /// Keeps the component at `index` of `id` for the next step.
    pub(super) fn keep(&mut self, id: NetId, index: usize) {
        if self.id != Some(id) {
            self.id = Some(id);
            self.components.clear();
        }
        if !self.components.contains(&index) {
            self.components.push(index);
        }
    }

    /// Lets go of what is kept of `id`, which is gone.
    pub(super) fn forget(&mut self, id: NetId) {
        if self.id == Some(id) {
            self.clear();
        }
    }

    /// Lets go of everything.
    pub(super) fn clear(&mut self) {
        self.id = None;
        self.components.clear();
    }

    /// A step of the predicted entity is taken at `now`, or is about to be.
    pub(super) fn asked(&mut self, now: Duration) {
        self.asked = now;
    }
}

impl ReplicationClient {
    /// [`take_correction`](Self::take_correction), with the components the
    /// server has taken off the entity since the last one: a
    /// [`Correction`] says only what it has.
    pub(crate) fn take_correction_and_removed(
        &mut self,
    ) -> Option<(Correction, Vec<ReplicatedComponent>)> {
        let removed = self.held_removed();
        let correction = self.correction.take();
        self.held.asked(self.now);
        self.held.clear();
        Some((correction?, removed))
    }

    /// Of what is held, what the server's entity no longer has.
    fn held_removed(&mut self) -> Vec<ReplicatedComponent> {
        self.hold_only_removed();
        let Some(schema) = self.schema.as_ref() else {
            return Vec::new();
        };
        let removed = self.held.components.iter();
        removed
            .filter_map(|&index| schema.local.get(index).copied().flatten())
            .collect()
    }

    /// Lets go of the values held, which a correction carries, and not of
    /// the absences, which it does not say.
    pub(super) fn hold_only_removed(&mut self) {
        let bound = self.held.id.and_then(|id| self.bound.get(&id));
        self.held.components.retain(|&index| {
            let value = bound.and_then(|bound| bound.mirror.get(index));
            value.is_some_and(Option::is_none)
        });
    }

    /// Writes what is held in the world if no step will take it: its entity
    /// is not the predicted one any more, its correction was taken without
    /// what the server took off it ([`take_correction`](Self::take_correction)), or
    /// nobody has asked for one in [`PATIENCE`]. The correction, if there
    /// still is one, stays for whoever predicts again.
    pub(super) fn release_held(&mut self, world: &mut World, registry: &ComponentRegistry) {
        let Some(id) = self.held.id else {
            return;
        };
        // `set_predicted` drops the correction of the one it leaves.
        let waited = self.now.saturating_sub(self.held.asked) > PATIENCE;
        if self.correction.is_some() && !waited {
            return;
        }
        if let (Some(schema), Some(bound)) = (self.schema.as_ref(), self.bound.get(&id)) {
            if world.is_alive(bound.entity) {
                for &index in &self.held.components {
                    let Some(component) = schema.local.get(index).copied().flatten() else {
                        continue;
                    };
                    match bound.mirror.get(index).and_then(Option::as_ref) {
                        None => registry.remove_replicated(component, world, bound.entity),
                        Some(value) => {
                            let applied =
                                registry.apply_replicated(component, world, bound.entity, value);
                            if let Err(error) = applied {
                                log::warn!("{}: {error}", component.name);
                            }
                        }
                    }
                }
            }
        }
        self.held.clear();
    }
}
