//! Lag compensation at a hundred lag-compensated colliders: a rewound ray
//! (the past poses put together, then the ray), the same ray at the live
//! world, and a tick's recording; and a tick's recording in 3D of the few
//! marked among the many parented.

use fanalor_assets::Meshes;
use fanalor_ecs::World;
use fanalor_physics2d::{query2d, PoseHistory2D, QueryFilter};
use fanalor_physics3d::{PhysicsWorld3D, PoseHistory3D, QueryFilter as QueryFilter3D};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::hierarchy::set_parent;
use fanalor_scene::{Collider2D, Collider3D, LagCompensated, SceneId, Transform2D, Transform3D};

use super::Bench;
use crate::harness::{iter, measure};

const ENTITIES: usize = 100;
/// A second of ticks at 60 a second: the default history.
const TICKS: u32 = 60;
/// A shot rewound eight and a half ticks: a round trip and a buffer.
const BACK: f64 = 8.5;

pub(super) fn benches() -> Vec<Bench> {
    // A few microseconds each: steadied (`Config::steady`).
    vec![
        Bench::new("lag/rewound-ray/100-entities", 15.0, |config| {
            let (world, history) = recorded();
            let at = f64::from(TICKS) - BACK;
            measure(
                &config.steady(),
                1,
                iter(|| {
                    history.rewound(&world, at).ray(
                        Vec2::new(-60.0, 0.5),
                        Vec2::X,
                        120.0,
                        QueryFilter::new(),
                    )
                }),
            )
            .into()
        }),
        Bench::new("lag/live-ray/100-entities", 15.0, |config| {
            let (world, _) = recorded();
            measure(
                &config.steady(),
                1,
                iter(|| {
                    query2d::ray(
                        &world,
                        Vec2::new(-60.0, 0.5),
                        Vec2::X,
                        120.0,
                        QueryFilter::new(),
                    )
                }),
            )
            .into()
        }),
        Bench::new("lag/record/100-entities", 15.0, |config| {
            let (world, mut history) = recorded();
            let mut tick = TICKS;
            measure(
                &config.steady(),
                1,
                iter(|| {
                    tick += 1;
                    history.record(&world, tick);
                }),
            )
            .into()
        }),
        Bench::new("lag/record-3d/30-of-5000", 15.0, |config| {
            let (world, mut history) = town();
            let mut tick = 1;
            measure(
                &config.steady(),
                1,
                iter(|| {
                    tick += 1;
                    history.record(&world, tick);
                }),
            )
            .into()
        }),
        Bench::new("lag/rewound-ray-3d/30-of-5000", 15.0, |config| {
            let (mut world, mut history) = town();
            history.record(&world, 2);
            // Stepped once: a query reads the shapes a step built.
            let mut physics = PhysicsWorld3D::new();
            physics.step_once(&mut world, &Meshes::new(), Vec3::ZERO, 1.0 / 60.0);
            let (from, filter) = (Vec3::new(-1.0, 0.0, 0.0), QueryFilter3D::new());
            measure(
                &config.steady(),
                1,
                iter(|| {
                    let past = history.rewound(&world, &physics, 1.5);
                    past.ray(from, Vec3::X, 120.0, filter)
                }),
            )
            .into()
        }),
    ]
}

/// Thirty lag-compensated characters, each with a piece under it, among five
/// thousand entities parented to a few hundred houses that nobody rewinds:
/// what a step records has to cost the thirty.
fn town() -> (World, PoseHistory3D) {
    let mut world = World::new();
    let spawn = |world: &mut World, n: usize| {
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        let at = Vec3::new((n % 100) as f32, 0.0, (n / 100) as f32);
        world.insert(entity, Transform3D::from_translation(at));
        world.insert(entity, Collider3D::cuboid(Vec3::splat(0.3)));
        entity
    };
    let under = |world: &mut World, n: usize, parent| {
        let entity = spawn(world, n);
        set_parent(world, entity, parent).expect("both are alive, and neither is above");
    };
    for house in 0..250 {
        let root = spawn(&mut world, house);
        (0..20).for_each(|piece| under(&mut world, piece, root));
    }
    for character in 0..30 {
        let body = spawn(&mut world, character);
        world.insert(body, LagCompensated);
        under(&mut world, 0, body);
    }
    let mut history = PoseHistory3D::new(TICKS as usize + 1);
    history.record(&world, 1);
    (world, history)
}

/// A hundred lag-compensated boxes in a row, moved and recorded for a
/// second's ticks, and a few walls that are not.
fn recorded() -> (World, PoseHistory2D) {
    let mut world = World::new();
    let movers: Vec<_> = (0..ENTITIES)
        .map(|n| {
            let entity = world.spawn();
            world.insert(
                entity,
                Transform2D::from_translation(Vec2::new(n as f32 - 50.0, 0.0)),
            );
            world.insert(
                entity,
                Collider2D::Box {
                    half_extents: Vec2::splat(0.3),
                },
            );
            world.insert(entity, LagCompensated);
            entity
        })
        .collect();
    for n in 0..10 {
        let wall = world.spawn();
        world.insert(
            wall,
            Transform2D::from_translation(Vec2::new(n as f32 * 10.0 - 50.0, 20.0)),
        );
        world.insert(wall, Collider2D::default());
    }
    let mut history = PoseHistory2D::new(TICKS as usize + 1);
    for tick in 1..=TICKS {
        for (n, &entity) in movers.iter().enumerate() {
            if let Some(t) = world.get_mut::<Transform2D>(entity) {
                t.translation.y = (tick as f32 * 0.1 + n as f32).sin();
            }
        }
        history.record(&world, tick);
    }
    (world, history)
}
