//! 3D characters moving among colliders none of them is near (#271): what
//! a move costs has to follow what is around it, not how much the level
//! holds.
//!
//! One character pacing times the query alone; a crowd, where every move
//! is one more thing for the next one's query to learn of, times keeping
//! the tree of bounds up to date
//! (docs/decisions/d165-a-query-looks-only-at-the-colliders-near-it.md).

use fanalor_assets::Meshes;
use fanalor_ecs::{Entity, World};
use fanalor_physics3d::{move_and_slide, PhysicsWorld3D};
use fanalor_render::glam::Vec3;
use fanalor_scene::{CharacterBody3D, Collider3D, ColliderShape3D, Transform3D};

use super::{Bench, Outcome};
use crate::harness::{iter, measure};

const STEP: f32 = 1.0 / 60.0;

/// Boxes too far from every character for a move to reach.
const FAR: usize = 800;

/// Characters in the crowd: a server's players and a zone's creatures.
const CROWD: usize = 100;

/// Moves timed per iteration of the one character, reported per move.
const MOVES: u32 = 100;

pub(super) fn benches() -> Vec<Bench> {
    vec![
        Bench::new("character3d/move/800-far", 15.0, |config| {
            let (mut world, physics, who) = level(1);
            if !walks(&mut world, &physics, who[0]) {
                return Outcome::Failed("the character has no floor under it".to_owned());
            }
            measure(
                config,
                MOVES,
                iter(|| {
                    for nth in 0..MOVES {
                        step(&mut world, &physics, who[0], nth);
                    }
                }),
            )
            .into()
        }),
        Bench::new("character3d/crowd/100-moves-800-far", 15.0, |config| {
            let (mut world, physics, crowd) = level(CROWD);
            if !crowd.iter().all(|who| walks(&mut world, &physics, *who)) {
                return Outcome::Failed("a character has no floor under it".to_owned());
            }
            let mut nth = 0;
            measure(
                config,
                1,
                iter(|| {
                    for who in &crowd {
                        step(&mut world, &physics, *who, nth);
                    }
                    nth += 1;
                }),
            )
            .into()
        }),
    ]
}

/// Moves `who` a tick's walk, there on even turns and back on odd ones.
fn step(world: &mut World, physics: &PhysicsWorld3D, who: Entity, nth: u32) -> bool {
    let way = if nth.is_multiple_of(2) { 3.0 } else { -3.0 };
    let velocity = Vec3::new(0.0, -0.16, way);
    move_and_slide(world, physics, who, velocity, STEP).is_some_and(|slide| slide.contact.on_floor)
}

/// Lets `who` down onto the floor, and answers whether it walks there.
fn walks(world: &mut World, physics: &PhysicsWorld3D, who: Entity) -> bool {
    for nth in 0..10 {
        step(world, physics, who, nth);
    }
    step(world, physics, who, 0) && step(world, physics, who, 1)
}

/// A floor, [`FAR`] boxes on one side of it and `characters` on the other,
/// two metres apart; one step run, so every shape is built.
fn level(characters: usize) -> (World, PhysicsWorld3D, Vec<Entity>) {
    let mut world = World::new();
    let mut put = |at: Vec3, collider: Collider3D| {
        let entity = world.spawn();
        world.insert(entity, Transform3D::from_translation(at));
        world.insert(entity, collider);
        entity
    };
    put(
        Vec3::new(0.0, -0.5, 0.0),
        Collider3D::cuboid(Vec3::new(200.0, 0.5, 200.0)),
    );
    for nth in 0..FAR {
        let (row, column) = ((nth / 30) as f32, (nth % 30) as f32);
        put(
            Vec3::new(20.0 + column * 4.0, 0.5, row * 4.0),
            Collider3D::cuboid(Vec3::splat(0.5)),
        );
    }
    let crowd: Vec<Entity> = (0..characters)
        .map(|nth| {
            let (row, column) = ((nth / 10) as f32, (nth % 10) as f32);
            put(
                Vec3::new(-20.0 - column * 2.0, 0.92, row * 2.0),
                Collider3D::new(ColliderShape3D::Capsule {
                    half_height: 0.9,
                    radius: 0.3,
                }),
            )
        })
        .collect();
    for who in &crowd {
        world.insert(*who, CharacterBody3D::default());
    }
    let mut physics = PhysicsWorld3D::new();
    physics.step_once(&mut world, &Meshes::new(), Vec3::ZERO, STEP);
    (world, physics, crowd)
}
