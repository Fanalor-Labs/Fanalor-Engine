//! Which colliders are lag-compensated: those on a mark and under one.

use std::sync::{Mutex, PoisonError};

use fanalor_ecs::hash::FastSet;
use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::{KeptChildren, MAX_DEPTH};
use fanalor_scene::{Collider3D, LagCompensated};

/// Finds the lag-compensated colliders, by a list of each entity's children
/// kept between one look and the next: a tick records, and every shot of it
/// looks again.
///
/// Behind a lock because a rewind has the history by `&`, and a history is
/// `Sync`. Nobody waits for it: a server's tick is one thread.
#[derive(Debug, Default)]
pub(super) struct Marked(Mutex<KeptChildren>);

/// A copied history finds its own.
impl Clone for Marked {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl Marked {
    /// Every entity with a [`Collider3D`] that is lag-compensated, sorted:
    /// each [`LagCompensated`] entity's own and every one under it, at most
    /// [`MAX_DEPTH`] links down — those [`compensated`](super::compensated)
    /// answers yes for, found from the marks down rather than from every
    /// collider up.
    pub(super) fn colliders(&self, world: &World) -> Vec<Entity> {
        let mut found = Vec::new();
        if world.component_count::<LagCompensated>() == 0 {
            return found;
        }
        // One left half way by a panic is made again.
        let mut kept = self.0.lock().unwrap_or_else(|poisoned| {
            let mut kept = PoisonError::into_inner(poisoned);
            self.0.clear_poison();
            *kept = KeptChildren::default();
            kept
        });
        kept.refresh(world);
        let mut seen = FastSet::default();
        let mut frontier = Vec::new();
        for (marked, _) in world.query::<LagCompensated>() {
            // Under a mark walked already: found from there, its links counted
            // from itself.
            if !seen.insert(marked) {
                continue;
            }
            frontier.push((marked, 0));
            while let Some((entity, depth)) = frontier.pop() {
                if world.get::<Collider3D>(entity).is_some() {
                    found.push(entity);
                }
                if depth >= MAX_DEPTH {
                    continue;
                }
                for &child in kept.children(entity) {
                    if seen.insert(child) {
                        // Links are counted from the nearest mark above.
                        let marked = world.get::<LagCompensated>(child).is_some();
                        frontier.push((child, if marked { 0 } else { depth + 1 }));
                    }
                }
            }
        }
        found.sort_unstable();
        found
    }
}
