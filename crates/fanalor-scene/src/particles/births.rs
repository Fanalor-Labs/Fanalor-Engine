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
        self.owe(emitting, rate, dt).all()
    }

    /// [`take`](Self::take), told apart: the bursts, and what the rate owes
    /// with the moment each comes due.
    pub(crate) fn owe(&mut self, emitting: bool, rate: f32, dt: f32) -> Owed {
        let rate = if rate.is_finite() { rate.max(0.0) } else { 0.0 };
        let mut owed = Owed {
            burst: std::mem::take(&mut self.burst),
            steady: 0,
            before: self.owed,
            rate,
        };
        if emitting {
            self.owed += rate * dt;
            let whole = self.owed.floor();
            self.owed -= whole;
            owed.steady = whole as u32;
        }
        owed
    }
}

/// What a step owes, taken.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Owed {
    /// Asked for at once.
    pub(crate) burst: u32,
    /// Come due at the rate through the step.
    pub(crate) steady: u32,
    /// The share of a particle owed as the step began.
    before: f32,
    rate: f32,
}

impl Owed {
    /// How many in all.
    pub(crate) fn all(&self) -> u32 {
        self.burst.saturating_add(self.steady)
    }

    /// How many seconds into the step of `dt` the one at `at` comes due, of
    /// the `of` of its [`steady`](Self::steady) there is room for: those
    /// left out are spread among them.
    pub(crate) fn moment(&self, at: u32, of: u32, dt: f32) -> f32 {
        let nth = (at + 1) as f32 * (self.steady as f32 / of as f32);
        let moment = (nth - self.before) / self.rate;
        if moment.is_finite() {
            moment.clamp(0.0, dt)
        } else {
            dt
        }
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
    fn each_of_the_rate_s_has_its_moment_however_the_time_is_cut() {
        let (mut births, mut start, mut due) = (Births::default(), 0.0, Vec::new());
        for dt in [0.25, 0.1, 0.4, 0.25] {
            let owed = births.owe(true, 10.0, dt);
            due.extend((0..owed.steady).map(|at| start + owed.moment(at, owed.steady, dt)));
            start += dt;
        }
        assert_eq!(due.len(), 10);
        for (at, due) in (1..).zip(due) {
            assert!((due - at as f32 * 0.1).abs() < 1e-6, "{at}: {due}");
        }
        // With room for two of ten, they are a half apart.
        let owed = Births::default().owe(true, 10.0, 1.0);
        assert_eq!([0, 1].map(|at| owed.moment(at, 2, 1.0)), [0.5, 1.0]);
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
