//! Ageing, moving and emitting 3D particles, once per frame.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Vec3};

use super::shape::{on_sphere, within};
use super::{Particle3D, ParticleEmitter3D};
use crate::hierarchy::world_matrix_3d;
use crate::particles::births::that_fit;
use crate::particles::over_life;
use crate::particles::rng::Rng;
use crate::particles::MAX_STEP;

/// Advances every 3D emitter by `dt` seconds. Returns the one-shot emitters
/// that have finished, for the caller to despawn.
pub fn advance(world: &mut World, dt: f32) -> Vec<Entity> {
    advance_where(world, dt, |_| true)
}

/// [`advance`] for only the emitters `which` picks — an editor previewing
/// the selected emitter while the rest of the scene holds still. The
/// finished one-shots it returns are among those.
pub fn advance_where(world: &mut World, dt: f32, which: impl Fn(Entity) -> bool) -> Vec<Entity> {
    if !dt.is_finite() || dt <= 0.0 {
        return Vec::new();
    }
    let dt = dt.min(MAX_STEP);
    // Each emitter's own chain, not the whole world's transforms: a level
    // has thousands of meshes and a few torches.
    let placed: Vec<(Entity, Affine3A)> = world
        .query::<ParticleEmitter3D>()
        .filter(|(entity, _)| which(*entity))
        .map(|(entity, _)| (entity, world_matrix_3d(world, entity)))
        .collect();
    let mut finished = Vec::new();
    for (entity, matrix) in placed {
        let Some(emitter) = world.get_mut::<ParticleEmitter3D>(entity) else {
            continue;
        };
        step(emitter, dt);
        emit(emitter, entity, matrix, dt);
        if emitter.is_finished() {
            finished.push(entity);
        }
    }
    finished
}

/// Ages and moves the living, and lets go of the dead.
fn step(emitter: &mut ParticleEmitter3D, dt: f32) {
    let acceleration = finite_or_zero(emitter.acceleration);
    let drag = finite_or(emitter.drag, 0.0).max(0.0);
    // What is left of a velocity after the step, and what the acceleration
    // adds to it: exact for any step, so a slow frame falls as far.
    let kept = (-drag * dt).exp();
    let gained = acceleration * if drag > 0.0 { (1.0 - kept) / drag } else { dt };
    let speed_curve = emitter.speed_curve.as_ref();
    for particle in &mut emitter.state.particles {
        particle.age += dt;
        let speed = match speed_curve {
            Some(_) => over_life::factor(speed_curve, particle.progress()),
            None => 1.0,
        };
        particle.velocity = particle.velocity * kept + gained;
        particle.position += particle.velocity * (speed * dt);
        particle.rotation += particle.spin * dt;
    }
    // One flung past what a number holds goes with the dead: it would be
    // drawn nowhere, and the emitter's bounds with it.
    emitter
        .state
        .particles
        .retain(|p| p.age < p.lifetime && p.position.is_finite());
}

/// Gives birth to what the step owes, as far as there is room.
fn emit(emitter: &mut ParticleEmitter3D, entity: Entity, matrix: Affine3A, dt: f32) {
    let state = &mut emitter.state;
    let births = state.births.take(emitter.emitting, emitter.rate, dt);
    let births = that_fit(births, state.particles.len(), emitter.max_particles);
    let rng = state
        .rng
        .get_or_insert_with(|| Rng::for_emitter(entity.index()));
    let axis = finite_or_zero(emitter.direction).normalize_or_zero();
    let half_spread = finite_or(emitter.spread, 0.0)
        .abs()
        .min(std::f32::consts::TAU)
        * 0.5;
    for _ in 0..births {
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
        let (position, velocity) = if emitter.world_space {
            (
                matrix.transform_point3(offset),
                matrix.transform_vector3(way * speed),
            )
        } else {
            (offset, way * speed)
        };
        if !(position.is_finite() && velocity.is_finite() && lifetime.is_finite()) {
            continue;
        }
        state.particles.push(Particle3D {
            position,
            velocity,
            age: 0.0,
            lifetime,
            rotation: finite_or(rotation, 0.0),
            spin: finite_or(spin, 0.0),
        });
    }
}

fn finite_or_zero(v: Vec3) -> Vec3 {
    if v.is_finite() {
        v
    } else {
        Vec3::ZERO
    }
}

fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}
