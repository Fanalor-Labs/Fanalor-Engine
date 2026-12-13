//! When to make the device again after a loss, and when to stop trying.
//!
//! The first try is at once. A try that fails — no adapter, a device lost
//! again before anything was built on it — is tried again after 1 s, then
//! 2 s. A loss soon after a recovery (within [`STREAK`]) counts with the
//! losses before it, so a device that is lost every time it is used is
//! tried [`TRIES`] times and then left lost: Chromium's ANGLE GL path, whose
//! first present destroys every WebGPU device (stage 165), would otherwise
//! rebuild every store a few times a second for ever. Pure, so its tests
//! run on a clock they set.

use std::time::Duration;

// `std::time::Instant` panics on the web; `web-time`'s is the same type
// natively and `performance.now()` there.
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

/// How many tries one run of losses gets before the device is left lost.
pub(super) const TRIES: u32 = 3;

/// How soon after a recovery a loss still counts with the ones before it.
pub(super) const STREAK: Duration = Duration::from_secs(10);

/// The wait before try `n` of a run (0-based): none, then 1 s, 2 s, ….
fn delay(n: u32) -> Duration {
    match n {
        0 => Duration::ZERO,
        n => Duration::from_secs(1 << (n - 1).min(4)),
    }
}

/// Where recovery stands: due when, tried how often, given up or not.
#[derive(Debug, Default)]
pub(super) struct Attempts {
    /// Tries made in this run of losses.
    tries: u32,
    /// When the next try is due; `None` while none is (the device lives,
    /// one is under way, or recovery gave up).
    due: Option<Instant>,
    /// When the device was last made again.
    recovered: Option<Instant>,
    /// Whether this run of losses used up its tries.
    gave_up: bool,
}

impl Attempts {
    /// A loss was noticed at `now`: a try is due — unless the run it
    /// continues has used its tries, in which case answers `false` (gave up).
    pub(super) fn lost(&mut self, now: Instant) -> bool {
        let continues = self
            .recovered
            .is_some_and(|at| now.saturating_duration_since(at) < STREAK);
        if !continues {
            self.tries = 0;
        }
        self.schedule(now)
    }

    /// Whether a try should start at `now`.
    pub(super) fn is_due(&self, now: Instant) -> bool {
        self.due.is_some_and(|at| at <= now)
    }

    /// A try starts: none is due until it ends.
    pub(super) fn begin(&mut self) {
        self.tries += 1;
        self.due = None;
    }

    /// The try failed at `now`: the next is due after its wait, or, the run
    /// out of tries, none (answers `false`).
    pub(super) fn failed(&mut self, now: Instant) -> bool {
        self.schedule(now)
    }

    /// The device was made again at `now`.
    pub(super) fn recovered(&mut self, now: Instant) {
        self.recovered = Some(now);
        self.due = None;
        self.gave_up = false;
    }

    /// Whether the run of losses used up its tries.
    #[cfg(test)]
    pub(super) fn gave_up(&self) -> bool {
        self.gave_up
    }

    /// The wait before the next try, while one is due.
    pub(super) fn wait(&self, now: Instant) -> Option<Duration> {
        self.due.map(|at| at.saturating_duration_since(now))
    }

    fn schedule(&mut self, now: Instant) -> bool {
        if self.tries >= TRIES {
            self.due = None;
            self.gave_up = true;
            return false;
        }
        self.due = Some(now + delay(self.tries));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_loss_is_tried_at_once_and_a_failed_try_after_1_then_2_seconds() {
        let start = Instant::now();
        let mut attempts = Attempts::default();
        assert!(
            !attempts.is_due(start),
            "nothing due while the device lives"
        );
        assert!(attempts.lost(start));
        assert!(attempts.is_due(start), "the first try at once");
        attempts.begin();
        assert!(!attempts.is_due(start + SECOND * 60), "none while one runs");
        assert!(attempts.failed(start));
        assert_eq!(attempts.wait(start), Some(SECOND), "the second after 1 s");
        assert!(!attempts.is_due(start + SECOND / 2));
        assert!(attempts.is_due(start + SECOND));
        attempts.begin();
        assert!(attempts.failed(start + SECOND));
        assert_eq!(
            attempts.wait(start + SECOND),
            Some(SECOND * 2),
            "the third after 2 s"
        );
        attempts.begin();
        assert!(
            !attempts.failed(start + SECOND * 3),
            "3 tries, then it gives up"
        );
        assert!(attempts.gave_up());
        assert!(!attempts.is_due(start + SECOND * 3600), "and tries no more");
    }

    #[test]
    fn a_loss_soon_after_each_recovery_gives_up_after_3() {
        let mut now = Instant::now();
        let mut attempts = Attempts::default();
        let mut recoveries = 0;
        while attempts.lost(now) {
            attempts.begin();
            attempts.recovered(now);
            recoveries += 1;
            // Lost again on the first present, a second later.
            now += SECOND;
        }
        assert_eq!(recoveries, TRIES, "3 recoveries, then left lost");
        assert!(attempts.gave_up());
    }

    #[test]
    fn a_loss_long_after_a_recovery_starts_a_new_run() {
        let mut now = Instant::now();
        let mut attempts = Attempts::default();
        for _ in 0..10 {
            assert!(attempts.lost(now), "every loss gets its try");
            attempts.begin();
            attempts.recovered(now);
            now += STREAK + SECOND;
        }
        assert!(!attempts.gave_up());
    }
}
