//! Giving birth to what an emitter owes: where, which way, and when in the
//! step.

use fanalor_ecs::Entity;
use fanalor_render::glam::{Affine3A, Vec3};

use super::motion::Coast;
use super::shape::{on_sphere, within};
use super::{finite_or_zero, Particle3D, ParticleEmitter3D};
use crate::particles::births::that_fit;
use crate::particles::rng::Rng;

/// The fastest an emitter is taken to move, in metres a second: past it, it
/// was put somewhere else. Past any car, arrow or rocket that trails smoke,
/// and what nine metres in one frame of sixty a second come to.
const FASTEST: f32 = 500.0;

/// Gives birth to what a step of `dt` seconds owes, as far as there is
/// room. A burst is born at the step's end, together. What the rate owes is
/// born through the step, each at its moment: for particles that stay in
/// the world, on the way from where the emitter was to `matrix`, where it
/// is, and as old as what was left of the step — so a fast emitter leaves a
/// trail, not a clump a frame.
pub(super) fn emit(emitter: &mut ParticleEmitter3D, entity: Entity, matrix: Affine3A, dt: f32) {
    let owed = emitter.state.births.owe(emitter.emitting, emitter.rate, dt);
    let alive = emitter.state.particles.len();
    let births = that_fit(owed.all(), alive, emitter.max_particles) as u32;
    let burst = births.min(owed.burst);
    let steady = births - burst;
    // Kept whether or not any is born: the next step starts from here.
    let last = emitter.state.pose.replace(matrix);
    let from = last
        .filter(|last| followed(last, &matrix, dt))
        .unwrap_or(matrix);
    let mut rng = *emitter
        .state
        .rng
        .get_or_insert_with(|| Rng::for_emitter(entity));
    for at in 0..births {
        let (mut particle, way) = newborn(emitter, &mut rng);
        let moment = match at.checked_sub(burst) {
            None => dt,
            Some(at) => owed.moment(at, steady, dt),
        };
        if emitter.world_space {
            let share = moment / dt;
            let offset = particle.position;
            let (left, here) = (
                from.transform_point3(offset),
                matrix.transform_point3(offset),
            );
            // Not `lerp`, which rounds where the two are one.
            particle.position = here + (left - here) * (1.0 - share);
            particle.velocity = between(
                from.transform_vector3(way),
                matrix.transform_vector3(way),
                share,
            );
        }
        if !(particle.position.is_finite()
            && particle.velocity.is_finite()
            && particle.lifetime.is_finite())
        {
            continue;
        }
        if moment < dt {
            Coast::new(emitter, dt - moment).carry(&mut particle);
            if particle.age >= particle.lifetime {
                continue;
            }
        }
        emitter.state.particles.push(particle);
    }
    emitter.state.rng = Some(rng);
}

/// A particle as it is born in the emitter's space, and its velocity there.
fn newborn(emitter: &ParticleEmitter3D, rng: &mut Rng) -> (Particle3D, Vec3) {
    let axis = finite_or_zero(emitter.direction).normalize_or_zero();
    let half_spread = finite_or(emitter.spread, 0.0)
        .abs()
        .min(std::f32::consts::TAU)
        * 0.5;
    let lifetime = rng.between(emitter.lifetime.0, emitter.lifetime.1).max(0.0);
    let speed = rng.between(emitter.speed.0, emitter.speed.1);
    let offset = emitter.shape.offset([rng.unit(), rng.unit(), rng.unit()]);
    let (a, b) = (rng.unit(), rng.unit());
    // No direction is outward; outward from the origin itself, any way.
    let axis = if axis == Vec3::ZERO {
        offset.normalize_or_zero()
    } else {
        axis
    };
    let way = if axis == Vec3::ZERO {
        on_sphere(a, b)
    } else {
        within(axis, half_spread, a, b)
    };
    let rotation = rng.between(emitter.rotation.0, emitter.rotation.1);
    let spin = rng.between(emitter.angular_velocity.0, emitter.angular_velocity.1);
    let velocity = way * speed;
    let particle = Particle3D {
        position: offset,
        velocity,
        age: 0.0,
        lifetime,
        rotation: finite_or(rotation, 0.0),
        spin: finite_or(spin, 0.0),
    };
    (particle, velocity)
}

/// Whether an emitter went from `last` to `now` in `dt` seconds, rather
/// than being put there.
fn followed(last: &Affine3A, now: &Affine3A, dt: f32) -> bool {
    last.is_finite() && last.translation.distance(now.translation) <= FASTEST * dt
}

/// A velocity `share` of the way from `a` to `b`, no slower for having
/// turned.
fn between(a: Vec3, b: Vec3, share: f32) -> Vec3 {
    if a == b {
        return b;
    }
    let (from, to) = (a.length(), b.length());
    a.lerp(b, share).normalize_or_zero() * (from + (to - from) * share)
}

fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}
