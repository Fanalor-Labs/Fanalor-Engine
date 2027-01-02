//! How a particle moves through a stretch of time: pulled and slowed by
//! the air, exactly, so where it gets to does not depend on how the time is
//! cut into frames.

use fanalor_render::glam::Vec3;

use super::{finite_or_zero, Particle3D, ParticleEmitter3D};
use crate::curve::Curve;
use crate::particles::over_life;

/// Under this much drag over a step the formulas divide two small numbers
/// by each other, and a few terms of their series are exact instead.
const LITTLE: f32 = 0.1;

/// A stretch of time as every particle of an emitter goes through it: the
/// whole solution of `v' = a − drag · v`, not a step of it.
pub(super) struct Coast<'a> {
    seconds: f32,
    /// What is left of a velocity at the end.
    kept: f32,
    /// The seconds' worth of a starting velocity that is covered.
    covered: f32,
    /// What the acceleration adds to the velocity.
    gained: Vec3,
    /// How far the acceleration carries one that started still.
    fallen: Vec3,
    speed_curve: Option<&'a Curve>,
}

impl<'a> Coast<'a> {
    /// `seconds` of `emitter`'s air. A drag that is negative or not finite
    /// is none, an acceleration that is not finite none either.
    pub fn new(emitter: &'a ParticleEmitter3D, seconds: f32) -> Self {
        let drag = if emitter.drag.is_finite() {
            emitter.drag.max(0.0)
        } else {
            0.0
        };
        let acceleration = finite_or_zero(emitter.acceleration);
        let (covered, twice) = integrals(drag, seconds);
        Self {
            seconds,
            kept: (-drag * seconds).exp(),
            covered,
            gained: acceleration * covered,
            fallen: acceleration * twice,
            speed_curve: emitter.speed_curve.as_ref(),
        }
    }

    /// Carries `particle` through it: older, moved, slowed and turned.
    pub fn carry(&self, particle: &mut Particle3D) {
        let speed = match self.speed_curve {
            // As it is halfway, which a straight curve averages to.
            Some(_) => {
                let halfway = particle.age + self.seconds * 0.5;
                let t = over_life::progress(halfway, particle.lifetime);
                over_life::factor(self.speed_curve, t)
            }
            None => 1.0,
        };
        particle.position += (particle.velocity * self.covered + self.fallen) * speed;
        particle.velocity = particle.velocity * self.kept + self.gained;
        particle.rotation += particle.spin * self.seconds;
        particle.age += self.seconds;
    }
}

/// `exp(−drag · t)` summed over `seconds`, once and twice: what a velocity
/// covers, and what an acceleration does. `seconds` and half its square
/// with no drag.
fn integrals(drag: f32, seconds: f32) -> (f32, f32) {
    let x = drag * seconds;
    if x < LITTLE {
        // (x − 1 + e^−x) / x², to the term an f32 no longer sees.
        let twice = 0.5 - x / 6.0 * (1.0 - x / 4.0 * (1.0 - x / 5.0 * (1.0 - x / 6.0)));
        let twice = twice * seconds * seconds;
        // The two are tied: what drag took is what was not covered.
        return (seconds - drag * twice, twice);
    }
    let covered = -(-x).exp_m1() / drag;
    (covered, (seconds - covered) / drag)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against the formulas in twice the digits, across the switch between
    /// the two ways and out to the ends.
    #[test]
    fn the_integrals_are_exact_for_any_drag() {
        for seconds in [1.0f32 / 144.0, 1.0 / 60.0, 0.1] {
            for drag in [1e-3f32, 0.1, 0.9, 1.1, 5.9, 6.1, 14.3, 14.5, 100.0, 1e6] {
                let (k, t) = (f64::from(drag), f64::from(seconds));
                let covered = -(-k * t).exp_m1() / k;
                // Under a thousandth even an f64 loses digits here.
                let twice = if k * t < 1e-3 {
                    t * t * (0.5 - k * t / 6.0 + (k * t).powi(2) / 24.0)
                } else {
                    (t - covered) / k
                };
                let (a, b) = integrals(drag, seconds);
                let off = |got: f32, want: f64| (f64::from(got) / want - 1.0).abs();
                assert!(off(a, covered) < 1e-6, "{drag} {seconds}: {a} {covered}");
                assert!(off(b, twice) < 3e-6, "{drag} {seconds}: {b} {twice}");
            }
            for none in [0.0, 1e-6, 1e-38] {
                let (a, b) = integrals(none, seconds);
                assert!((a / seconds - 1.0).abs() < 1e-6, "{none}: {a}");
                assert!((b / (seconds * seconds) - 0.5).abs() < 1e-6, "{none}: {b}");
            }
        }
    }
}
