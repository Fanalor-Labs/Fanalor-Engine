//! The hips and a swinging foot, on a rig of two legs over a floor with a
//! step 0.3 m down ahead (−Z) of the player: the left foot planted on the
//! floor, the right reaching over the step.

use fanalor_scene::hierarchy::{resolve_parents, set_parent};
use fanalor_scene::{Collider3D, ColliderShape3D, RigidBody3D, SceneId};

use super::*;

/// How far down the step is, and where it starts.
const STEP: f32 = 0.3;
const STEP_Z: f32 = -0.2;

fn spawn(world: &mut World, name: &str, parent: Option<Entity>, at: Vec3) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Name::new(name));
    world.insert(e, Transform3D::from_translation(at));
    if let Some(parent) = parent {
        set_parent(world, e, parent).expect("a plain reparent");
    }
    e
}

/// A static box from `low` to `high`.
fn slab(world: &mut World, low: Vec3, high: Vec3) {
    let e = world.spawn();
    world.insert(e, Transform3D::from_translation((low + high) / 2.0));
    world.insert(e, RigidBody3D::default());
    world.insert(e, Collider3D::cuboid((high - low) / 2.0));
}

/// The rig: the player, its hips, and its right thigh (lifted to swing).
struct Rig {
    world: World,
    hips: Entity,
    thigh_r: Entity,
}

fn rig() -> Rig {
    let mut world = World::new();
    let skin = CharacterBody3D::default().skin;
    // The floor a skin under the model's origin, and the step down ahead.
    let top = -skin;
    slab(
        &mut world,
        Vec3::new(-5.0, top - 1.0, STEP_Z),
        Vec3::new(5.0, top, 5.0),
    );
    slab(
        &mut world,
        Vec3::new(-5.0, top - 1.0, -5.0),
        Vec3::new(5.0, top - STEP, STEP_Z),
    );
    let player = spawn(&mut world, "Player", None, Vec3::new(0.0, 0.9, 0.0));
    world.insert(
        player,
        Player {
            grounded: true,
            ..Player::default()
        },
    );
    world.insert(player, CharacterBody3D::default());
    world.insert(
        player,
        Collider3D::new(ColliderShape3D::Capsule {
            half_height: 0.9,
            radius: 0.3,
        }),
    );
    let model = spawn(
        &mut world,
        animate::MODEL,
        Some(player),
        Vec3::new(0.0, -0.9, 0.0),
    );
    let hips = spawn(&mut world, HIPS, Some(model), Vec3::new(0.0, 0.95, 0.0));
    let mut thighs = Vec::new();
    // The right foot 0.28 m ahead: over the step, inside the capsule.
    for (foot, x, z) in [(FEET[0], -0.09, 0.0), (FEET[1], 0.09, -0.28)] {
        let side = &foot[foot.len() - 1..];
        let thigh = spawn(
            &mut world,
            &format!("Thigh{side}"),
            Some(hips),
            Vec3::new(x, -0.05, z),
        );
        let shin = spawn(
            &mut world,
            &format!("Shin{side}"),
            Some(thigh),
            Vec3::new(0.0, -0.42, 0.0),
        );
        let tip = spawn(&mut world, foot, Some(shin), Vec3::new(0.0, -0.48, 0.0));
        let target = format!("Target{side}");
        spawn(&mut world, &target, Some(model), Vec3::ZERO);
        world.insert(
            tip,
            TwoBoneIk3D {
                target,
                root: 4,
                ..TwoBoneIk3D::default()
            },
        );
        thighs.push(thigh);
    }
    resolve_parents(&mut world);
    Rig {
        world,
        hips,
        thigh_r: thighs[1],
    }
}

impl Rig {
    /// The right foot lifted `lift` metres, as a clip swings it.
    fn lift(&mut self, lift: f32) {
        let thigh = self
            .world
            .get_mut::<Transform3D>(self.thigh_r)
            .expect("a joint");
        thigh.translation.y = -0.05 + lift;
    }

    /// How far the hips are lowered after `frames` frames placed.
    fn placed(&mut self, feet: &mut Feet, physics: &PhysicsWorld3D, frames: u32) -> f32 {
        for _ in 0..frames {
            feet.place(&mut self.world, physics, 1.0 / 60.0);
        }
        0.95 - self
            .world
            .get::<Transform3D>(self.hips)
            .expect("a joint")
            .translation
            .y
    }
}

#[test]
fn a_foot_swung_over_a_step_asks_nothing_and_one_planted_there_keeps_asking() {
    let mut rig = rig();
    let physics = PhysicsWorld3D::default();
    let mut feet = Feet::default();
    // Swung over the step, the right foot lowers nothing.
    rig.lift(2.0 * CONTACT);
    let swung = rig.placed(&mut feet, &physics, 60);
    assert!(swung.abs() < 1e-6, "the hips were lowered {swung} m");
    // Planted there, it does: eased, a frame's share at first.
    rig.lift(0.0);
    let first = rig.placed(&mut feet, &physics, 1);
    let share = 1.0 - (-HIPS_RATE / 60.0).exp();
    assert!(
        (first - STEP * share).abs() < 1e-4,
        "lowered {first} m in a frame"
    );
    let planted = rig.placed(&mut feet, &physics, 59);
    assert!((planted - STEP).abs() < 1e-3, "lowered {planted} m planted");
    // Lifted again to swing, the hips stay down for it.
    rig.lift(2.0 * CONTACT);
    let held = rig.placed(&mut feet, &physics, 30);
    assert!((held - STEP).abs() < 1e-3, "lowered {held} m swinging");
}
