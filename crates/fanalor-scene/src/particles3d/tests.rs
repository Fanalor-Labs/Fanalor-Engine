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

/// Where one is a second after it was let go at 5 m/s along X, falling, in
/// frames of `1 / fps`.
fn after_a_second(drag: f32, fps: u32) -> Particle3D {
    let mut world = World::new();
    let e = at_origin(
        &mut world,
        ParticleEmitter3D {
            acceleration: Vec3::new(0.0, -8.0, 0.0),
            drag,
            direction: Vec3::X,
            speed: (5.0, 5.0),
            ..volley(1)
        },
    );
    // Born at the end of the first.
    for _ in 0..=fps {
        advance(&mut world, 1.0 / fps as f32);
    }
    get(&world, e).particles()[0]
}

#[test]
fn it_goes_and_falls_as_far_at_any_frame_rate() {
    // So little drag is none, and gravity still pulls.
    for drag in [0.0f32, 1e-6, 0.4, 2.0, 10.0] {
        let k = f64::from(drag);
        let (covered, fallen) = if k < 1e-3 {
            (1.0, 0.5)
        } else {
            let covered = -(-k).exp_m1() / k;
            (covered, (1.0 - covered) / k)
        };
        let want = Vec3::new(5.0 * covered as f32, -8.0 * fallen as f32, 0.0);
        let speed = Vec3::new(5.0 * (-drag).exp(), -8.0 * covered as f32, 0.0);
        for fps in [10, 30, 60, 144] {
            let p = after_a_second(drag, fps);
            let off = (p.position - want).abs().max_element();
            assert!(off < 1e-4, "{drag} at {fps}: {} {want}", p.position);
            let off = (p.velocity - speed).abs().max_element();
            assert!(off < 1e-4, "{drag} at {fps}: {} {speed}", p.velocity);
        }
    }
}

/// One that leaves 600 a second where it is, going at 30 m/s along X for
/// half a second in frames of `1 / fps`.
fn trailing(fps: u32) -> (World, Entity) {
    let mut world = World::new();
    let emitter = ParticleEmitter3D {
        rate: 600.0,
        lifetime: (10.0, 10.0),
        speed: (0.0, 0.0),
        acceleration: Vec3::ZERO,
        max_particles: 10_000,
        ..ParticleEmitter3D::default()
    };
    let e = at_origin(&mut world, emitter);
    for at in 0..=fps / 2 {
        let x = 30.0 * at as f32 / fps as f32;
        world.insert(e, Transform3D::from_translation(Vec3::new(x, 0.0, 0.0)));
        advance(&mut world, 1.0 / fps as f32);
    }
    (world, e)
}

#[test]
fn a_fast_emitter_leaves_an_even_trail_each_as_old_as_its_place() {
    for fps in [10, 30, 60, 144] {
        let (world, e) = trailing(fps);
        let mut trail: Vec<_> = get(&world, e)
            .particles()
            .iter()
            .filter(|p| p.position.x > 0.0)
            .map(|p| (p.position.x, p.age))
            .collect();
        trail.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!((298..=301).contains(&trail.len()), "{fps}: {}", trail.len());
        for pair in trail.windows(2) {
            let apart = pair[1].0 - pair[0].0;
            assert!((apart - 0.05).abs() < 1e-3, "{fps}: {pair:?}");
        }
        for (x, age) in trail {
            assert!((age - (15.0 - x) / 30.0).abs() < 1e-3, "{fps}: {x} {age}");
        }
    }
}

#[test]
fn a_burst_stays_together_however_fast_it_goes() {
    let mut world = World::new();
    let e = at_origin(&mut world, volley(0));
    advance(&mut world, FRAME);
    let there = Vec3::new(0.5, 0.0, 0.0);
    world.insert(e, Transform3D::from_translation(there));
    let emitter = world.get_mut::<ParticleEmitter3D>(e).expect("an emitter");
    emitter.burst(50);
    advance(&mut world, FRAME);
    let particles = get(&world, e).particles();
    assert_eq!(particles.len(), 50);
    assert!(particles
        .iter()
        .all(|p| p.position == there && p.age == 0.0));
}

#[test]
fn a_teleported_emitter_leaves_nothing_on_the_way() {
    // Nine metres in a frame is one by itself; three, once it is said.
    for (far, said) in [(9.0, false), (3.0, true)] {
        let (mut world, e) = trailing(60);
        let before = get(&world, e).alive();
        let to = 15.0 + far;
        world.insert(e, Transform3D::from_translation(Vec3::new(to, 0.0, 0.0)));
        if said {
            crate::physics_interpolation::reset_interpolation(&mut world, e);
        }
        advance(&mut world, FRAME);
        let trail = get(&world, e).particles();
        assert!(trail.len() > before, "what it had is there still");
        for p in &trail[before..] {
            assert_eq!(p.position.x, to, "{far}");
        }
    }
}

#[test]
fn one_shot_after_another_from_one_place_differ() {
    let mut world = World::new();
    let mut shots = Vec::new();
    for _ in 0..3 {
        let e = at_origin(&mut world, presets::Preset3D::Sparks.emitter());
        run(&mut world, 0.5);
        shots.push((e.index(), get(&world, e).particles().to_vec()));
        world.despawn(e);
    }
    assert!(shots.iter().all(|(place, _)| *place == shots[0].0));
    assert!(shots[0].1 != shots[1].1 && shots[1].1 != shots[2].1);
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
