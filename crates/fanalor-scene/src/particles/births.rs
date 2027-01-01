//! How many particles an emitter owes: the rate's share of one not yet
//! born, and the bursts waiting.
//!
//! Counts and seconds only, with no position in them, so an emitter of
//! either dimension keeps one.

/// The births an emitter owes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Births {
    /// The share of a particle the rate owes, below one between steps.
    owed: f32,
    /// Particles asked for at once, on top of the rate.
    burst: u32,
}

impl Births {
    /// Asks for `count` more at once on the next step.
    pub(crate) fn burst(&mut self, count: u32) {
        self.burst = self.burst.saturating_add(count);
    }

    /// Whether a burst is still waiting.
    pub(crate) fn has_burst(&self) -> bool {
        self.burst > 0
    }

    /// Takes what a step of `dt` seconds owes: every burst waiting and,
    /// while `emitting`, the whole particles of `rate` a second. A rate that
    /// is negative or not finite is none.
    pub(crate) fn take(&mut self, emitting: bool, rate: f32, dt: f32) -> u32 {
        let rate = if rate.is_finite() { rate.max(0.0) } else { 0.0 };
        let mut births = std::mem::take(&mut self.burst);
        if emitting {
            self.owed += rate * dt;
            let whole = self.owed.floor();
            self.owed -= whole;
            births = births.saturating_add(whole as u32);
        }
        births
    }
}

/// How many of `births` there is room for with `alive` already, of an
/// emitter that holds at most `max_particles`, never over
/// [`MAX_PARTICLES`](super::MAX_PARTICLES).
pub(crate) fn that_fit(births: u32, alive: usize, max_particles: u32) -> usize {
    let cap = max_particles.min(super::MAX_PARTICLES) as usize;
    (births as usize).min(cap.saturating_sub(alive))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rate_s_remainder_is_carried_to_the_next_step() {
        let mut births = Births::default();
        let born: Vec<u32> = (0..4).map(|_| births.take(true, 6.0, 0.25)).collect();
        assert_eq!(born, [1, 2, 1, 2]);
    }

    #[test]
    fn a_burst_is_owed_once_whether_or_not_it_emits() {
        let mut births = Births::default();
        births.burst(3);
        births.burst(u32::MAX);
        assert!(births.has_burst());
        assert_eq!(births.take(false, 100.0, 1.0), u32::MAX);
        assert!(!births.has_burst());
        assert_eq!(births.take(false, 100.0, 1.0), 0);
    }

    #[test]
    fn a_rate_that_is_no_rate_owes_nothing() {
        let mut births = Births::default();
        for rate in [-5.0, f32::NAN, f32::INFINITY] {
            assert_eq!(births.take(true, rate, 1.0), 0, "{rate}");
        }
        assert_eq!(births.take(true, 2.0, 1.0), 2, "nothing left over");
    }

    #[test]
    fn births_wait_for_room() {
        assert_eq!(that_fit(5, 7, 10), 3);
        assert_eq!(that_fit(5, 12, 10), 0);
        assert_eq!(that_fit(u32::MAX, 0, u32::MAX), 10_000);
    }
}
