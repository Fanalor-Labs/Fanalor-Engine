//! The beat natively kept by a frame that draws nothing.
//!
//! A drawn frame waits in `present` for the display (vsync), and that is all
//! the pacing `ControlFlow::Poll` has. A frame with nothing to present (a
//! lost device, `device_lost.rs`) returns at once, so under Poll the loop
//! would spin a core and tick the game as fast as it can. Such frames wait
//! for the next 1/60 s instead: `native.rs` sets `ControlFlow::WaitUntil`,
//! and redraws on `StartCause::ResumeTimeReached`. The browser needs none of
//! this, because its redraws already come from `requestAnimationFrame`.

use std::time::{Duration, Instant};

/// The gap between frames that draw nothing: 60 a second.
pub(super) const UNDRAWN_PERIOD: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// When the next undrawn frame is due.
#[derive(Debug, Default)]
pub(super) struct Pacer {
    /// The beat the last undrawn frame was given; `None` after a drawn one.
    next: Option<Instant>,
}

impl Pacer {
    /// After a frame that drew nothing, ending at `now`: when the next one
    /// is due. It stays on the last frame's beat, so a steady loop keeps 60 a
    /// second. It is never in the past, so a late frame does not set off a
    /// burst to catch up.
    pub(super) fn undrawn(&mut self, now: Instant) -> Instant {
        let next = self.next.map_or(now + UNDRAWN_PERIOD, |last| {
            (last + UNDRAWN_PERIOD).max(now)
        });
        self.next = Some(next);
        next
    }

    /// After a drawn frame: vsync paces again, and a later undrawn frame
    /// starts a fresh beat.
    pub(super) fn drawn(&mut self) {
        self.next = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instant_frames_keep_sixty_a_second_on_a_steady_clock() {
        let start = Instant::now();
        let mut pacer = Pacer::default();
        let mut now = start;
        let mut frames = 0;
        // Each frame takes no time; the loop sleeps until the due time.
        // One second, as the period rounds it.
        while now < start + UNDRAWN_PERIOD * 60 {
            frames += 1;
            now = pacer.undrawn(now);
        }
        assert_eq!(frames, 60);
    }

    #[test]
    fn a_slow_frame_is_followed_at_once_and_never_by_a_burst() {
        let start = Instant::now();
        let mut pacer = Pacer::default();
        let slow = Duration::from_millis(40);
        let first = pacer.undrawn(start);
        // That frame ran 40 ms: the next is due now, not in the past.
        let late = first + slow;
        assert_eq!(pacer.undrawn(late), late);
        // Then the beat goes on from there, one period at a time.
        assert_eq!(pacer.undrawn(late), late + UNDRAWN_PERIOD);

        pacer.drawn();
        let fresh = late + slow;
        assert_eq!(pacer.undrawn(fresh), fresh + UNDRAWN_PERIOD);
    }

    #[test]
    fn frames_over_a_wall_clock_quarter_second_stay_near_sixty_a_second() {
        // The real clock and a real sleep, standing in for `WaitUntil`.
        let wall = Duration::from_millis(250);
        let start = Instant::now();
        let mut pacer = Pacer::default();
        let mut frames = 0u32;
        while start.elapsed() < wall {
            frames += 1;
            let due = pacer.undrawn(Instant::now());
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
        }
        // 15 at 60 a second; a spinning loop would make millions. A loaded
        // machine may sleep long, so the floor is loose and the ceiling is
        // the bound that matters.
        assert!(
            (5..=16).contains(&frames),
            "{frames} undrawn frames in 250 ms"
        );
    }
}
