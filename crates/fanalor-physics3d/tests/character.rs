//! A capsule character walked, dropped and jumped around a small level
//! by `move_and_slide`, as a game's fixed tick would, with the 3D world
//! stepping after each move.

mod common;

use common::{Scene, DT, GRAVITY};
use fanalor_ecs::Entity;
use fanalor_physics3d::move_and_slide;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{CharacterBody3D, Collider3D, ColliderShape3D, Transform3D};

/// The capsule's half height, caps included, and radius: 1.8 m tall.
const HALF_HEIGHT: f32 = 0.9;
const RADIUS: f32 = 0.3;

/// A capsule character standing with its feet at `feet`.
fn character(scene: &mut Scene, feet: Vec3) -> Entity {
    let entity = scene.spawn(Transform3D::from_translation(
        feet + Vec3::Y * (HALF_HEIGHT + CharacterBody3D::default().skin),
    ));
    scene.world.insert(
        entity,
        Collider3D::new(ColliderShape3D::Capsule {
            half_height: HALF_HEIGHT,
            radius: RADIUS,
        }),
    );
    scene.world.insert(entity, CharacterBody3D::default());
    entity
}

/// A static box of `half` extents at `at`, turned by `rotation`.
fn block(scene: &mut Scene, at: Vec3, half: Vec3, rotation: Quat) -> Entity {
    let entity = scene.spawn(Transform3D {
        rotation,
        ..Transform3D::from_translation(at)
    });
    scene.world.insert(entity, Collider3D::cuboid(half));
    entity
}

/// Runs `ticks` fixed ticks of a game holding `walk` across and falling,
/// the world stepping after each, and answers the velocity it ends with.
fn run(
    scene: &mut Scene,
    entity: Entity,
    mut velocity: Vec3,
    walk: Option<Vec3>,
    ticks: u32,
) -> Vec3 {
    for _ in 0..ticks {
        velocity += GRAVITY * DT;
        if let Some(walk) = walk {
            velocity.x = walk.x;
            velocity.z = walk.z;
        }
        velocity = move_and_slide(&mut scene.world, &scene.physics, entity, velocity, DT)
            .expect("a character")
            .velocity;
        scene.step();
    }
    velocity
}

/// Where the character's feet are: its centre less the capsule's half.
fn feet(scene: &Scene, entity: Entity) -> Vec3 {
    scene.position(entity) - Vec3::Y * HALF_HEIGHT
}

fn body(scene: &Scene, entity: Entity) -> &CharacterBody3D {
    scene
        .world
        .get::<CharacterBody3D>(entity)
        .expect("a character")
}

// A crate root's modules sit beside it, so the folder is named.
#[path = "character/diagonal.rs"]
mod diagonal;
#[path = "character/ground.rs"]
mod ground;
#[path = "character/push.rs"]
mod push;
#[path = "character/refresh.rs"]
mod refresh;
#[path = "character/riding.rs"]
mod riding;
#[path = "character/slopes.rs"]
mod slopes;
