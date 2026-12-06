//! What a step keeps between calls.

use fanalor_jobs::JobPool;

use crate::cache::ImpulseCache;
use crate::colliders::ShapeCache;
use crate::constraint::ContactConstraint;
use crate::narrow::Narrow;
use crate::sleep::Sleep;
use crate::usable::Warnings;

/// Most workers a world's own pool has. The parallel phases are about a
/// third of a big step; past three workers (four threads with the caller)
/// the gate gained nothing measurable, and a pool per world sized to every
/// core competes with every other pool the engine keeps (stage 148
/// review). An engine that has a pool hands it in instead.
pub const OWN_WORKERS: usize = 3;

/// What a step keeps between calls: geometry, parry's per-pair state and
/// the impulses.
#[derive(Debug, Default)]
pub struct StepState {
    /// Every collider's parry geometry.
    pub shapes: ShapeCache,
    /// Every overlapping pair's manifolds.
    pub narrow: Narrow,
    /// Every contact point's last impulses.
    pub impulses: ImpulseCache,
    /// The constraints' storage, reused: only the step that fills it reads it.
    pub constraints: Vec<ContactConstraint>,
    /// The world's own threads, used when no pool is handed in: made the
    /// first time a step has [`crate::broad::PARALLEL_COLLIDERS`] colliders or
    /// [`crate::narrow::PARALLEL_PAIRS`] pairs (a small scene never starts one), and at
    /// most [`OWN_WORKERS`] of them.
    pub jobs: Option<JobPool>,
    /// What was said about bodies and joints the step cannot simulate as
    /// they are.
    pub warnings: Warnings,
    /// Which bodies are asleep, and how each was left.
    pub sleep: Sleep,
}

impl StepState {
    /// Forgets everything: a new scene.
    pub fn clear(&mut self) {
        self.shapes.clear();
        self.narrow.clear();
        self.impulses.clear();
        self.constraints.clear();
        self.warnings.reset();
        self.sleep.clear();
    }

    /// Starts the world's own threads the first time a step is `big`
    /// enough to want them and none were handed in; they then stay.
    pub(super) fn start_jobs(&mut self, big: bool, shared: bool) {
        if big && !shared && self.jobs.is_none() {
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
            self.jobs = Some(JobPool::new(cores.saturating_sub(1).min(OWN_WORKERS)));
        }
    }
}
