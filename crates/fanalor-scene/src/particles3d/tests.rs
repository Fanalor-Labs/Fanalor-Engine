//! What an emitter's particles do from frame to frame.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Quat;

use super::*;
use crate::hierarchy::Parent;
use crate::{SceneId, Transform3D};

const FRAME: f32 = 1.0 / 60.0;

fn spawn(world: &mut World, placement: Transform3D, emitter: ParticleEmitter3D) -> Entity {
    let entity = world.spawn();
    world.insert(entity, placement);
    world.insert(entity, emitter);
    entity
}

fn at_origin(world: &mut World, emitter: ParticleEmitter3D) -> Entity {
    spawn(world, Transform3D::default(), emitter)
}

fn get(world: &World, entity: Entity) -> &ParticleEmitter3D {
    world.get::<ParticleEmitter3D>(entity).expect("an emitter")
}

fn run(world: &mut World, seconds: f32) -> Vec<Entity> {
    let mut finished = Vec::new();
    for _ in 0..(seconds / FRAME).round() as usize {
        finished.extend(advance(world, FRAME));
    }
    finished
}

/// An emitter that lets `count` go on its next step, straight up at one
/// metre a second with nothing pulling on them.
fn volley(count: u32) -> ParticleEmitter3D {
    let mut emitter = ParticleEmitter3D {
        emitting: false,
        lifetime: (10.0, 10.0),
        speed: (1.0, 1.0),
        spread: 0.0,
        acceleration: Vec3::ZERO,
        max_particles: 10_000,
        ..ParticleEmitter3D::default()
    };
    emitter.burst(count);
    emitter
}

#[test]
fn a_rate_emits_that_many_per_second_up_to_the_most() {
    let mut world = World::new();
    let steady = ParticleEmitter3D {
        rate: 30.0,
        lifetime: (10.0, 10.0),
        ..ParticleEmitter3D::default()
    };
    let free = at_origin(&mut world, steady.clone());
    let capped = at_origin(
        &mut world,
        ParticleEmitter3D {
            max_particles: 10,
            ..steady
        },
    );
    run(&mut world, 1.0);
    let alive = get(&world, free).alive();
    assert!((29..=31).contains(&alive), "{alive}");
    assert_eq!(get(&world, capped).alive(), 10);
}

#[test]
fn particles_die_at_the_end_of_their_life_and_a_one_shot_is_finished_once() {
    let mut world = World::new();
    let e = at_origin(
        &mut world,
        ParticleEmitter3D {
            lifetime: (0.5, 0.5),
            one_shot: true,
            ..volley(8)
        },
    );
    assert!(run(&mut world, 0.4).is_empty());
    assert_eq!(get(&world, e).alive(), 8);
    let finished = advance(&mut world, 0.1);
    assert!(finished.is_empty(), "born in the first step, aged since");
    assert!(run(&mut world, 0.2).contains(&e));
    assert_eq!(get(&world, e).alive(), 0);
}

#[test]
fn they_leave_along_the_direction_within_the_spread() {
    let mut world = World::new();
    let toward = Vec3::new(1.0, 1.0, 0.0);
    let e = at_origin(
        &mut world,
        ParticleEmitter3D {
            direction: toward,
            spread: 0.6,
            ..volley(500)
        },
    );
    advance(&mut world, FRAME);
    let widest = get(&world, e)
        .particles()
        .iter()
        .map(|p| p.velocity.angle_between(toward))
        .fold(0.0, f32::max);
    assert!((0.28..0.301).contains(&widest), "{widest}");
}

#[test]
fn no_direction_is_outward_from_where_each_is_born() {
    let mut world = World::new();
    let ring = at_origin(
        &mut world,
        ParticleEmitter3D {
            direction: Vec3::ZERO,
            shape: EmitShape3D::Ring {
                inner: 1.0,
                outer: 1.0,
            },
            ..volley(100)
        },
    );
    let point = at_origin(
        &mut world,
        ParticleEmitter3D {
            direction: Vec3::ZERO,
            ..volley(400)
        },
    );
    advance(&mut world, FRAME);
    for p in get(&world, ring).particles() {
        assert!((p.velocity - p.position).length() < 1.0e-4, "{p:?}");
    }
    // From a point, every way, evenly.
    let sum: Vec3 = get(&world, point)
        .particles()
        .iter()
        .map(|p| p.velocity)
        .sum();
    assert!((sum / 400.0).length() < 0.15, "{sum}");
}

#[test]
fn gravity_and_drag_act_the_same_at_any_frame_rate() {
    let fall = |frame: f32| {
        let mut world = World::new();
        let e = at_origin(
            &mut world,
            ParticleEmitter3D {
                acceleration: Vec3::new(0.0, -8.0, 0.0),
                drag: 2.0,
                speed: (0.0, 0.0),
                ..volley(1)
            },
        );
        advance(&mut world, frame);
        for _ in 0..(3.0 / frame).round() as usize {
            advance(&mut world, frame);
        }
        get(&world, e).particles()[0].velocity.y
    };
    let (slow, fast) = (fall(0.1), fall(1.0 / 120.0));
    assert!((slow - fast).abs() < 1.0e-3, "{slow} {fast}");
    // Terminal: acceleration over drag.
    assert!((fast + 4.0).abs() < 0.02, "{fast}");
}

#[test]
fn curves_act_over_the_life_and_a_still_one_stays() {
    let mut world = World::new();
    let e = at_origin(
        &mut world,
        ParticleEmitter3D {
            speed_curve: Some(Curve::constant(0.0)),
            ..volley(1)
        },
    );
    run(&mut world, 1.0);
    let p = get(&world, e).particles()[0];
    assert_eq!(p.position, Vec3::ZERO);
    assert_eq!(p.velocity, Vec3::Y, "its velocity is its own still");
}

#[test]
fn world_space_leaves_them_behind_and_local_takes_them_along() {
    let mut world = World::new();
    let parent = world.spawn();
    world.insert(
        parent,
        Transform3D {
            translation: Vec3::new(10.0, 0.0, 0.0),
            rotation: Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2),
            ..Transform3D::default()
        },
    );
    let under = |world: &mut World, emitter| {
        let e = spawn(
            world,
            Transform3D::from_translation(Vec3::new(0.0, 2.0, 0.0)),
            emitter,
        );
        world.insert(e, Parent::resolved(SceneId::new(), parent));
        e
    };
    let left = under(&mut world, volley(1));
    let taken = under(
        &mut world,
        ParticleEmitter3D {
            world_space: false,
            ..volley(1)
        },
    );
    advance(&mut world, FRAME);
    // The parent's turn lays +Y along +X.
    let p = get(&world, left).particles()[0];
    assert!(
        (p.position - Vec3::new(12.0, 0.0, 0.0)).length() < 1.0e-4,
        "{p:?}"
    );
    assert!((p.velocity - Vec3::X).length() < 1.0e-4, "{p:?}");
    let p = get(&world, taken).particles()[0];
    assert_eq!((p.position, p.velocity), (Vec3::ZERO, Vec3::Y));
}

#[test]
fn a_step_of_no_time_changes_nothing_and_one_alone_is_picked() {
    let mut world = World::new();
    let a = at_origin(&mut world, volley(4));
    let b = at_origin(&mut world, volley(4));
    for dt in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        advance(&mut world, dt);
    }
    assert_eq!(get(&world, a).alive(), 0);
    advance_where(&mut world, FRAME, |e| e == b);
    assert_eq!((get(&world, a).alive(), get(&world, b).alive()), (0, 4));
}

#[test]
fn broken_numbers_make_no_particle_that_is_none() {
    let mut world = World::new();
    let e = at_origin(
        &mut world,
        ParticleEmitter3D {
            direction: Vec3::splat(f32::NAN),
            spread: f32::NAN,
            acceleration: Vec3::splat(f32::INFINITY),
            drag: f32::NAN,
            rotation: (f32::NAN, f32::NAN),
            shape: EmitShape3D::Sphere {
                radius: f32::INFINITY,
            },
            speed_curve: Some(Curve::constant(f32::NAN)),
            ..volley(20)
        },
    );
    run(&mut world, 0.5);
    assert_eq!(get(&world, e).alive(), 20);
    for p in get(&world, e).particles() {
        assert!(p.position.is_finite() && p.velocity.is_finite() && p.rotation.is_finite());
    }
    let adrift = spawn(
        &mut world,
        Transform3D::from_translation(Vec3::splat(f32::NAN)),
        volley(5),
    );
    advance(&mut world, FRAME);
    assert_eq!(get(&world, adrift).alive(), 0);
}

#[test]
fn one_seed_an_entity_plays_the_same_twice() {
    let play = || {
        let mut world = World::new();
        let e = at_origin(&mut world, presets::Preset3D::Fire.emitter());
        run(&mut world, 1.0);
        get(&world, e).particles().to_vec()
    };
    assert_eq!(play(), play());
}
