//! What the server says of the predicted entity, kept off the world until
//! a step can bring it up to now.
//!
//! A snapshot says how the entity was a round trip ago. Written as it
//! comes, a frame drawn before the next fixed step — any screen quicker
//! than the step has them — would show that past: a blow back at its
//! beginning, for a frame. So what comes waits for the step, which puts it
//! on and replays the inputs since ([`Prediction`](crate::Prediction)).
//!
//! Only while a `Prediction` is stepping it. Once a step goes by without
//! one ([`ReplicationClient::end_step`]) — the player is dead, or stunned —
//! or no step comes at all for [`PATIENCE`] — paused, a level loading —
//! what waited is written, and what comes after is written as it comes.
//!
//! Its interpolated components (where it is) never wait: the world's copy
//! is the client's own from the first, and only a correction moves it.

use std::time::Duration;

use fanalor_ecs::World;
use fanalor_scene::{ComponentRegistry, ReplicatedComponent};

use super::{Correction, ReplicationClient};
use crate::wire::NetId;

/// How long what came waits for a step when none is run: many steps of any
/// game, and short enough for a paused one not to see it late.
const PATIENCE: Duration = Duration::from_millis(250);

/// The components of the predicted entity whose newest value, or absence,
/// is not in the world yet: by server index, the value being the mirror's.
#[derive(Debug, Default)]
pub(super) struct Held {
    id: Option<NetId>,
    components: Vec<usize>,
    /// Whether a `Prediction` is stepping the predicted entity.
    stepped: bool,
    /// Whether it has asked for a correction since the last step's end.
    asked: bool,
    /// When it last did, whether or not there was one.
    asked_at: Duration,
}

impl Held {
    /// Whether what comes of the predicted entity is to wait.
    pub(super) fn waits(&self) -> bool {
        self.stepped
    }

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
            self.let_go();
        }
    }

    /// Nobody steps the predicted entity: what is kept is to be written.
    pub(super) fn stop(&mut self) {
        self.stepped = false;
        self.asked = false;
    }

    fn let_go(&mut self) {
        self.id = None;
        self.components.clear();
    }
}

impl ReplicationClient {
    /// [`take_correction`](Self::take_correction) for a step that replays
    /// from it, with the components the server has taken off the entity
    /// since the last one: a [`Correction`] says only what it has.
    pub(crate) fn take_correction_to_replay(
        &mut self,
    ) -> Option<(Correction, Vec<ReplicatedComponent>)> {
        self.held.stepped = true;
        self.held.asked = true;
        self.held.asked_at = self.now;
        // With none, what is kept stays, to be written (`release_held`): it
        // is of the entity predicted before this one. With one, it is this
        // one's, whose snapshot brought both.
        let correction = self.correction.take()?;
        let removed = self.held_components().filter(|(_, value)| value.is_none());
        let removed = removed.map(|(component, _)| component).collect();
        self.held.let_go();
        Some((correction, removed))
    }

    /// Tells the client a fixed step has ended: with no
    /// [`Prediction`](crate::Prediction) stepped in it, what the server has
    /// said of the predicted entity waits for none, and is written in
    /// `world`. The engine's loop calls it after each fixed tick; a loop of
    /// one's own that does not has it written a quarter of a second later.
    pub fn end_step(&mut self, world: &mut World, registry: &ComponentRegistry) {
        if !std::mem::take(&mut self.held.asked) {
            self.held.stop();
        }
        self.release_held(world, registry);
    }

    /// Writes what is held in the world unless a step is to take it with
    /// its correction.
    pub(super) fn release_held(&mut self, world: &mut World, registry: &ComponentRegistry) {
        if self.now.saturating_sub(self.held.asked_at) > PATIENCE {
            self.held.stop();
        }
        let Some(id) = self.held.id else {
            return;
        };
        if self.held.stepped && self.predicted == Some(id) && self.correction.is_some() {
            return;
        }
        if let Some(entity) = self.entity(id).filter(|&entity| world.is_alive(entity)) {
            for (component, value) in self.held_components() {
                let Some(value) = value else {
                    registry.remove_replicated(component, world, entity);
                    continue;
                };
                if let Err(error) = registry.apply_replicated(component, world, entity, value) {
                    log::warn!("{}: {error}", component.name);
                }
            }
        }
        self.held.let_go();
    }

    /// What is held, each component with the server's newest value of it.
    fn held_components(&self) -> impl Iterator<Item = (ReplicatedComponent, Option<&[u8]>)> {
        let bound = self.held.id.and_then(|id| self.bound.get(&id));
        let known = self.schema.as_ref().zip(bound);
        known.into_iter().flat_map(|(schema, bound)| {
            self.held.components.iter().filter_map(|&index| {
                let component = schema.local.get(index).copied().flatten()?;
                Some((component, bound.mirror.get(index)?.as_deref()))
            })
        })
    }
}
