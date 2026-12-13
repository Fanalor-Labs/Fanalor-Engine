//! When to make the device again after a loss, and when to stop trying.
//!
//! Each loss gets [`TRIES`] tries: the first at once, then — a try that
//! fails: no adapter, a device lost again before anything was built on it
//! — after 1, 2, 4 and 8 s, 15 s in all. A driver reset (Windows' TDR) can
//! take seconds to hand a device out again; a budget of 3 s would give up
//! on a GPU that comes back.
//!
//! A loss soon after a recovery (within [`STREAK`]) is a *quick* loss: it
//! starts its tries further along the waits (1 s after the first such,
//! 2 s after the second), and the [`QUICK_LOSSES`]th in a row leaves the
//! device lost. That is the guard against a device lost every time it is
//! used: Chromium's ANGLE GL path, whose first present destroys every
//! WebGPU device (stage 165), would otherwise rebuild every store every
//! few seconds for ever. A recovery gives the next loss its tries afresh;
//! only the count of quick losses carries over. Pure, so its tests run on
//! a clock they set.

use std::time::Duration;

// `std::time::Instant` panics on the web; `web-time`'s is the same type
// natively and `performance.now()` there.
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

/// How many tries one loss gets before the device is left lost.
pub(super) const TRIES: u32 = 5;

/// How many losses in a row, each soon after a recovery, leave the device
/// lost.
pub(super) const QUICK_LOSSES: u32 = 3;

/// How soon after a recovery a loss is a quick one.
pub(super) const STREAK: Duration = Duration::from_secs(10);

/// The wait before the `n`th step along the waits (0-based): none, then
/// 1 s, 2 s, 4 s, 8 s, at most 16 s.
fn delay(n: u32) -> Duration {
    match n {
        0 => Duration::ZERO,
        n => Duration::from_secs(1 << (n - 1).min(4)),
    }
}

/// Why the device was left lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GaveUp {
    /// One loss used its [`TRIES`].
    Tries,
    /// [`QUICK_LOSSES`] losses in a row, each soon after a recovery.
    QuickLosses,
}

impl std::fmt::Display for GaveUp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Tries => write!(f, "after {TRIES} tries"),
            Self::QuickLosses => write!(
                f,
                "after {} losses in a row, each within {} s of the device being made again",
                QUICK_LOSSES + 1,
                STREAK.as_secs()
            ),
        }
    }
}

/// Where recovery stands: due when, tried how often, given up or not.
#[derive(Debug, Default)]
pub(super) struct Attempts {
    /// Tries made for this loss.
    tries: u32,
    /// Losses in a row each soon after a recovery, this one included.
    quick: u32,
    /// When the next try is due; `None` while none is (the device lives,
    /// one is under way, or recovery gave up).
    due: Option<Instant>,
    /// When the device was last made again.
    recovered: Option<Instant>,
    /// Why the device is left lost, once it is.
    gave_up: Option<GaveUp>,
}

impl Attempts {
    /// A loss was noticed at `now`: a try is due — unless it is one quick
    /// loss too many, in which case answers `false` (gave up).
    pub(super) fn lost(&mut self, now: Instant) -> bool {
        let quick = self
            .recovered
            .is_some_and(|at| now.saturating_duration_since(at) < STREAK);
        self.quick = if quick { self.quick + 1 } else { 0 };
        self.tries = 0;
        if self.quick >= QUICK_LOSSES {
            return self.give_up(GaveUp::QuickLosses);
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

    /// The try failed at `now`: the next is due after its wait, or, the
    /// loss out of tries, none (answers `false`).
    pub(super) fn failed(&mut self, now: Instant) -> bool {
        self.schedule(now)
    }

    /// The device was made again at `now`: the next loss gets its tries
    /// afresh.
    pub(super) fn recovered(&mut self, now: Instant) {
        self.recovered = Some(now);
        self.tries = 0;
        self.due = None;
        self.gave_up = None;
    }

    /// Why the device is left lost, once it is.
    pub(super) fn gave_up(&self) -> Option<GaveUp> {
        self.gave_up
    }

    /// The wait before the next try, while one is due.
    pub(super) fn wait(&self, now: Instant) -> Option<Duration> {
        self.due.map(|at| at.saturating_duration_since(now))
    }

    fn schedule(&mut self, now: Instant) -> bool {
        if self.tries >= TRIES {
            return self.give_up(GaveUp::Tries);
        }
        self.due = Some(now + delay(self.tries + self.quick));
        true
    }

    fn give_up(&mut self, why: GaveUp) -> bool {
        self.due = None;
        self.gave_up = Some(why);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    /// Fails every try of a loss at `now`, each when due: the waits between.
    fn fail_every_try(attempts: &mut Attempts, mut now: Instant) -> Vec<Duration> {
        let mut waits = Vec::new();
        while let Some(wait) = attempts.wait(now) {
            waits.push(wait);
            now += wait;
            assert!(attempts.is_due(now));
            attempts.begin();
            attempts.failed(now);
        }
        waits
    }

    #[test]
    fn a_loss_is_tried_at_once_then_after_1_2_4_and_8_seconds() {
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
        assert!(!attempts.is_due(start + SECOND / 2));
        assert!(attempts.is_due(start + SECOND), "the second after 1 s");

        let mut attempts = Attempts::default();
        attempts.lost(start);
        let waits = fail_every_try(&mut attempts, start);
        let secs: Vec<u64> = waits.iter().map(Duration::as_secs).collect();
        assert_eq!(secs, [0, 1, 2, 4, 8], "5 tries over 15 s");
        assert_eq!(attempts.gave_up(), Some(GaveUp::Tries));
        assert!(!attempts.is_due(start + SECOND * 3600), "and tries no more");
    }

    #[test]
    fn a_recovery_on_the_last_try_gives_a_loss_soon_after_its_tries_afresh() {
        let mut now = Instant::now();
        let mut attempts = Attempts::default();
        assert!(attempts.lost(now));
        for _ in 0..TRIES - 1 {
            now += attempts.wait(now).expect("a try is due");
            attempts.begin();
            assert!(attempts.failed(now));
        }
        now += attempts.wait(now).expect("the last try is due");
        attempts.begin();
        attempts.recovered(now);

        // Lost again 9 s later: a quick loss, with all its tries.
        now += SECOND * 9;
        assert!(attempts.lost(now), "tried again");
        assert_eq!(attempts.wait(now), Some(SECOND), "a quick loss waits 1 s");
        let waits = fail_every_try(&mut attempts, now);
        assert_eq!(waits.len(), TRIES as usize, "every try: {waits:?}");
        assert_eq!(attempts.gave_up(), Some(GaveUp::Tries));
    }

    #[test]
    fn a_loss_soon_after_each_recovery_gives_up_after_3_recoveries() {
        let mut now = Instant::now();
        let mut attempts = Attempts::default();
        let mut recoveries = 0;
        let mut waits = Vec::new();
        while attempts.lost(now) {
            let wait = attempts.wait(now).expect("a try is due");
            waits.push(wait.as_secs());
            now += wait;
            attempts.begin();
            attempts.recovered(now);
            recoveries += 1;
            // Lost again on the first present, a second later.
            now += SECOND;
        }
        assert_eq!(recoveries, QUICK_LOSSES, "3 recoveries, then left lost");
        assert_eq!(waits, [0, 1, 2], "each quick loss waits longer");
        assert_eq!(attempts.gave_up(), Some(GaveUp::QuickLosses));
    }

    #[test]
    fn a_loss_long_after_a_recovery_starts_a_new_run() {
        let mut now = Instant::now();
        let mut attempts = Attempts::default();
        for _ in 0..10 {
            assert!(attempts.lost(now), "every loss gets its try");
            assert!(attempts.is_due(now), "at once");
            attempts.begin();
            attempts.recovered(now);
            now += STREAK + SECOND;
        }
        assert_eq!(attempts.gave_up(), None);
    }
}
