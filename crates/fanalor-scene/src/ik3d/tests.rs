//! Stage 176's acceptance for the solvers, on a world of bare joints: a
//! 0.45/0.42 m limb reaching 1000 seeded targets, weights, a scaled and a
//! mirrored root (`tests/limb.rs`), the look-at's cone (`tests/look.rs`),
//! and the problems (`tests/problems.rs`). What they share is here.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};

use super::*;
use crate::hierarchy::{drawn_matrix_3d, set_parent};
use crate::{Name, SceneId, Transform3D};

pub(super) const UPPER: f32 = 0.45;
pub(super) const LOWER: f32 = 0.42;

/// A little seeded generator, the same numbers on every machine.
pub(super) struct Seeded(pub(super) u64);

impl Seeded {
    pub(super) fn next(&mut self) -> f32 {
        // xorshift64*, the top 24 bits as a fraction.
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let bits = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40;
        bits as f32 / (1u64 << 24) as f32
    }

    pub(super) fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next()
    }

    /// A direction, uniform on the sphere.
    pub(super) fn direction(&mut self) -> Vec3 {
        let z = self.range(-1.0, 1.0);
        let a = self.range(0.0, std::f32::consts::TAU);
        let r = (1.0 - z * z).max(0.0).sqrt();
        Vec3::new(r * a.cos(), r * a.sin(), z)
    }

    pub(super) fn rotation(&mut self, most: f32) -> Quat {
        Quat::from_axis_angle(self.direction(), self.range(-most, most))
    }
}

pub(super) fn spawn(world: &mut World, name: &str, transform: Transform3D) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Name::new(name));
    world.insert(entity, transform);
    entity
}

pub(super) fn at(x: f32, y: f32, z: f32) -> Transform3D {
    Transform3D::from_translation(Vec3::new(x, y, z))
}

/// The angle between two rotations, in radians: read off their
/// difference's vector part, which keeps its precision near zero where
/// `Quat::angle_between`'s arc cosine of a dot near one does not (it
/// answers 7e-4 rad for two rotations a few 1e-7 apart).
pub(super) fn apart(a: Quat, b: Quat) -> f32 {
    let d = a * b.inverse();
    2.0 * d.xyz().length().min(1.0).asin()
}

/// A rig: a root, a limb of three joints under it hanging down, and a
/// target and a pole beside the limb under the root.
pub(super) struct Rig {
    pub(super) world: World,
    pub(super) root: Entity,
    pub(super) joints: [Entity; 3],
    pub(super) target: Entity,
    pub(super) pole: Entity,
}

impl Rig {
    pub(super) fn new(root: Transform3D) -> Self {
        let mut world = World::new();
        let root = spawn(&mut world, "Root", root);
        let base = spawn(&mut world, "Thigh", at(0.1, 1.0, 0.0));
        let mid = spawn(
            &mut world,
            "Shin",
            at(0.0, -UPPER, 0.0).with_rotation(Quat::from_rotation_x(0.2)),
        );
        let tip = spawn(&mut world, "Foot", at(0.0, -LOWER, 0.0));
        let target = spawn(&mut world, "target", at(0.3, 0.4, 0.2));
        let pole = spawn(&mut world, "pole", at(0.1, 0.6, 2.0));
        for (child, parent) in [
            (base, root),
            (mid, base),
            (tip, mid),
            (target, root),
            (pole, root),
        ] {
            set_parent(&mut world, child, parent).expect("a plain reparent");
        }
        world.insert(
            tip,
            TwoBoneIk3D {
                target: "target".to_owned(),
                pole: Some("pole".to_owned()),
                ..TwoBoneIk3D::default()
            },
        );
        Self {
            world,
            root,
            joints: [base, mid, tip],
            target,
            pole,
        }
    }

    pub(super) fn position(&self, entity: Entity) -> Vec3 {
        drawn_matrix_3d(&self.world, entity).transform_point3(Vec3::ZERO)
    }

    /// Puts `entity` at `world` in the world, under its parent.
    pub(super) fn place(&mut self, entity: Entity, world: Vec3) {
        let target = Transform3D::from_translation(world);
        assert!(crate::hierarchy::set_world_transform_3d(
            &mut self.world,
            entity,
            &target
        ));
    }

    pub(super) fn rotations(&self) -> [Quat; 3] {
        self.joints
            .map(|j| self.world.get::<Transform3D>(j).expect("a joint").rotation)
    }

    pub(super) fn set_rotations(&mut self, rotations: [Quat; 3]) {
        for (joint, rotation) in self.joints.into_iter().zip(rotations) {
            self.world
                .get_mut::<Transform3D>(joint)
                .expect("a joint")
                .rotation = rotation;
        }
    }

    pub(super) fn ik(&mut self) -> &mut TwoBoneIk3D {
        self.world
            .get_mut::<TwoBoneIk3D>(self.joints[2])
            .expect("the IK")
    }

    pub(super) fn solve(&mut self) {
        Ik3D::new().apply(&mut self.world);
    }
}

mod hinge;
mod limb;
mod look;
mod problems;
mod put_back;
