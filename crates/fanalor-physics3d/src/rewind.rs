//! The 3D world's colliders as they were: a ring of past poses, and
//! queries run against them — lag compensation's half that knows no
//! network, the twin of `fanalor_physics2d::rewind`.
//!
//! A server remembers, once per tick, where each lag-compensated collider
//! was ([`PoseHistory3D::record`]). Given a moment of the past in ticks —
//! fractional, the moment a client was drawing when it fired —
//! [`PoseHistory3D::rewound`] answers a [`Rewound3D`]: the same ray, shape
//! cast and overlap [`crate::query3d`] runs, with each lag-compensated
//! collider placed between the two recorded ticks around that moment
//! (interpolated as a client draws a `Transform3D`: lerp, slerp, lerp).
//! Everything else — the level, entities not marked — is queried as it is
//! now.
//!
//! **Which colliders**: every [`Collider3D`] on a [`LagCompensated`]
//! entity *or under one* — a body's compound (a crate's lid, a character's
//! model with a collider per limb) is rewound with the body that is
//! marked, each piece at its own composed pose. 2D has no compounds, so
//! its history keeps the marked entity's own collider; here the pieces
//! are found down the hierarchy from each mark, no deeper than a collider
//! looks up for its body. A game with nothing marked pays one
//! count a tick; one with marks pays for the marked, their pieces, and,
//! when anything is parented, one pass over the parent links.
//!
//! A collider unchanged since the tick before shares that tick's copy,
//! so a convex hull is not cloned every tick, nor on every rewind.
//!
//! The live world is never changed: the rewound poses are a table
//! [`crate::query3d`]'s collider walk reads in place of the world's. The
//! geometry is the step's shape cache, as every query's is; a collider's
//! *shape* is recorded with its pose, so a crouch that swapped a tall
//! capsule for a short one is tested at the one it had.
//!
//! Who is there, as in 2D: a collider spawned after the moment is not; one
//! despawned since is not either; one recorded at the tick before the
//! moment but not after is held at the earlier pose.
//!
//! **Interpolated per collider, in world space.** A piece of a compound is
//! recorded at its composed pose and moved straight between two ticks,
//! where the client composes it under its body's interpolated pose and so
//! swings it on an arc. A body turning a full turn a second at 60 ticks a
//! second puts a piece a metre from its centre at most 1.4 mm off the
//! arc, under a capsule's skin.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use fanalor_ecs::hash::FastSet;
use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::{self, ChildIndex, Parent, MAX_DEPTH};
use fanalor_scene::interpolate::Interpolate;
use fanalor_scene::{Collider3D, LagCompensated, Transform3D};

use crate::query3d::Poses3D;
use crate::usable;

mod rewound;

pub use rewound::Rewound3D;

/// One tick's poses, sorted by collider entity.
#[derive(Debug, Clone)]
struct Entry {
    tick: u32,
    poses: Vec<(Entity, Arc<Collider3D>, Transform3D)>,
}

impl Entry {
    fn find(&self, entity: Entity) -> Option<&(Entity, Arc<Collider3D>, Transform3D)> {
        self.poses
            .binary_search_by_key(&entity, |(e, _, _)| *e)
            .ok()
            .map(|i| &self.poses[i])
    }
}

/// The last few ticks of every lag-compensated [`Collider3D`]'s pose,
/// oldest first, at most [`capacity`](Self::capacity) of them.
#[derive(Debug, Clone)]
pub struct PoseHistory3D {
    capacity: usize,
    entries: VecDeque<Entry>,
}

impl PoseHistory3D {
    /// A ring of `capacity` ticks (at least two: one to interpolate from,
    /// one to).
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(2);
        Self {
            capacity,
            entries: VecDeque::with_capacity(capacity),
        }
    }

    /// A ring covering `history` at a tick of `step` seconds, and the tick
    /// now: `history / step + 1` ticks.
    pub fn covering(history: Duration, step: f32) -> Self {
        let step = f64::from(step.max(1e-4));
        let ticks = (history.as_secs_f64() / step).ceil();
        // A history of hours is a mistake in a config, not a ring to fill.
        Self::new(ticks.clamp(0.0, 1e6) as usize + 1)
    }

    /// How many ticks it keeps.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// How many ticks it holds.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it holds nothing yet.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The oldest tick held.
    pub fn oldest(&self) -> Option<u32> {
        self.entries.front().map(|e| e.tick)
    }

    /// The newest tick held: "now", for a rewind.
    pub fn newest(&self) -> Option<u32> {
        self.entries.back().map(|e| e.tick)
    }

    /// Forgets every tick: a new session, a new world.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Records the collider and composed world pose of every
    /// lag-compensated [`Collider3D`] — on a [`LagCompensated`] entity or
    /// under one — as `tick`. Call it once a tick, after the step that
    /// moved them. A tick not after the newest held starts the history
    /// again; the oldest tick goes once the ring is full, its storage
    /// reused. A collider whose pose cannot be composed (a transform that
    /// is not finite) is left out of the tick, as the step leaves it out.
    pub fn record(&mut self, world: &World, tick: u32) {
        if self.newest().is_some_and(|newest| tick <= newest) {
            log::debug!("3D pose history: tick {tick} is not after the last; starting again");
            self.entries.clear();
        }
        let mut poses = if self.entries.len() >= self.capacity {
            let mut reused = self
                .entries
                .pop_front()
                .map(|e| e.poses)
                .unwrap_or_default();
            reused.clear();
            reused
        } else {
            Vec::new()
        };
        let last = self.entries.back();
        poses.extend(
            compensated_colliders(world)
                .into_iter()
                .filter_map(|entity| {
                    let collider = world.get::<Collider3D>(entity)?;
                    let pose = usable::composed_pose(world, entity).ok()?;
                    // Unchanged since the last tick: its copy, not another.
                    let shared = last
                        .and_then(|last| last.find(entity))
                        .map(|(_, kept, _)| kept)
                        .filter(|kept| ***kept == *collider)
                        .map_or_else(|| Arc::new(collider.clone()), Arc::clone);
                    Some((entity, shared, pose))
                }),
        );
        self.entries.push_back(Entry { tick, poses });
    }

    /// The tick a rewind to `tick` reads: no earlier than the oldest held.
    /// `None` when it reads the world as it is — nothing held, or `tick`
    /// at or past the newest.
    pub fn clamp(&self, tick: f64) -> Option<f64> {
        let (oldest, newest) = (self.oldest()?, self.newest()?);
        if tick.is_nan() || tick >= f64::from(newest) {
            return None;
        }
        Some(tick.max(f64::from(oldest)))
    }

    /// The world as it was at `tick` (fractional): every lag-compensated
    /// collider at its pose then, interpolated between the two ticks
    /// around it, and hidden if it was not there yet. Earlier than the
    /// oldest tick held is the oldest; at or past the newest, or with
    /// nothing held, it is the world as it is ([`Rewound3D::live`]).
    ///
    /// Bound by the live world: a collider despawned since is not found.
    /// `physics` lends the geometry, as to every query.
    pub fn rewound<'w>(
        &self,
        world: &'w World,
        physics: &'w crate::PhysicsWorld3D,
        tick: f64,
    ) -> Rewound3D<'w> {
        let Some(tick) = self.clamp(tick) else {
            return Rewound3D::live(world, physics);
        };
        // The newest tick at or before the moment, and the one after it.
        let after = self.entries.partition_point(|e| f64::from(e.tick) <= tick);
        let Some(from) = after.checked_sub(1).and_then(|i| self.entries.get(i)) else {
            return Rewound3D::live(world, physics);
        };
        let to = self.entries.get(after);
        let t = to.map_or(0.0, |to| {
            let span = f64::from(to.tick) - f64::from(from.tick);
            ((tick - f64::from(from.tick)) / span) as f32
        });

        let mut poses = Poses3D::default();
        for entity in compensated_colliders(world) {
            let pose = from.find(entity).map(|(_, collider, before)| {
                let at = match to.and_then(|to| to.find(entity)) {
                    Some((_, _, after)) if t > 0.0 => before.interpolate(after, t),
                    _ => *before,
                };
                (Arc::clone(collider), at)
            });
            poses.insert(entity, pose);
        }
        Rewound3D::past(world, physics, poses, tick)
    }
}

/// Every entity with a [`Collider3D`] that is lag-compensated, sorted:
/// each [`LagCompensated`] entity's own and every one under it, at most
/// [`MAX_DEPTH`] links down — those [`compensated`] answers yes for,
/// found from the marks down rather than from every collider up.
fn compensated_colliders(world: &World) -> Vec<Entity> {
    let mut found = Vec::new();
    if world.component_count::<LagCompensated>() == 0 {
        return found;
    }
    let children = (world.component_count::<Parent>() > 0).then(|| ChildIndex::new(world));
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
            let Some(children) = children.as_ref().filter(|_| depth < MAX_DEPTH) else {
                continue;
            };
            for &child in children.children(entity) {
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

/// Whether `entity`'s collider is lag-compensated: it, or an entity above
/// it, is marked. Walks at most [`MAX_DEPTH`] links, so a cycle in a
/// broken file ends.
pub fn compensated(world: &World, entity: Entity) -> bool {
    let mut cursor = entity;
    for _ in 0..=MAX_DEPTH {
        if world.get::<LagCompensated>(cursor).is_some() {
            return true;
        }
        let Some(parent) = hierarchy::parent_of(world, cursor) else {
            return false;
        };
        cursor = parent;
    }
    false
}

#[cfg(test)]
mod tests;
