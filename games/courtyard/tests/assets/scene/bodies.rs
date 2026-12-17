//! What the players move or take: the crates, the door on its hinge,
//! the gems. Each replicated: the server's physics moves the crates and
//! the door, and its rules take the gems; every client is sent them
//! wherever its player is. The gems because there are four and the HUD
//! counts them; the crates and the door because they are part of the
//! level — out of interest a client took them out of its world, and the
//! doorway stood open from the spawn, 21 m away (stage 162). Five bodies
//! that sleep most of the time cost next to nothing to send; interest
//! still leaves the other players out. The crates and the door are on the
//! movers' layer, which a ragdoll does not look at (`courtyard::layers`).

use courtyard::Gem;
use fanalor_assets::{BuiltinMesh, MeshPath};
use fanalor_render::glam::{EulerRot, Quat, Vec3};
use fanalor_scene::joint::{AngleLimit, RestSpring};
use fanalor_scene::{
    Collider3D, Joint3D, JointKind3D, MeshInstance3D, Replicated, RigidBody3D, Sensor, Transform3D,
};

use super::{path, v, Build};
use crate::layout::*;

impl Build<'_> {
    pub(super) fn crates(&mut self) {
        for (i, at) in CRATES.into_iter().enumerate() {
            let root = self.model(
                "models/crate.glb",
                &format!("Crate {}", i + 1),
                Transform3D::from_translation(v(at)),
            );
            self.app.world.insert(root, RigidBody3D::new_dynamic(20.0));
            self.app
                .world
                .insert(root, Collider3D::cuboid(Vec3::splat(0.5)));
            self.app.world.insert(root, courtyard::layers::movers());
            self.app
                .world
                .insert(root, Replicated::default().always_relevant());
            self.keep(root);
        }
    }

    /// The door in the north wall: a body on a hinge up its edge, held to
    /// the world, turning either way up to 100° and swinging itself gently
    /// back to its spring's rest; no motor of its own — the panel beside
    /// it puts one on while it sends the door somewhere, and moves the
    /// rest there (`courtyard::door`).
    pub(super) fn door(&mut self) {
        let [w, h, t] = DOOR_SIZE;
        let hinge = Vec3::new(DOORWAY[0] + DOOR_GAP, DOOR_LIFT, NORTH_WALL);
        let root = self.model(
            "models/door.glb",
            courtyard::door::DOOR,
            Transform3D::from_translation(hinge),
        );
        let world = &mut self.app.world;
        world.insert(root, RigidBody3D::new_dynamic(15.0));
        world.insert(root, courtyard::layers::movers());
        world.insert(
            root,
            Collider3D::cuboid(Vec3::new(w / 2.0, h / 2.0, t / 2.0)).with_offset(Vec3::new(
                w / 2.0,
                h / 2.0,
                0.0,
            )),
        );
        let swing = 100f32.to_radians();
        world.insert(
            root,
            Joint3D {
                anchor_a: Vec3::ZERO,
                anchor_b: hinge,
                kind: JointKind3D::Hinge {
                    axis: Vec3::Y,
                    limit: Some(AngleLimit {
                        lower: -swing,
                        upper: swing,
                    }),
                    motor: None,
                    spring: Some(RestSpring {
                        hertz: 0.15,
                        damping_ratio: 1.0,
                        rest: 0.0,
                    }),
                },
                ..Joint3D::default()
            },
        );
        world.insert(root, Replicated::default().always_relevant());
        self.keep(root);
    }

    pub(super) fn gems(&mut self) {
        for (i, at) in GEMS.into_iter().enumerate() {
            let tilt = Quat::from_euler(EulerRot::YXZ, 0.0, 45f32.to_radians(), 45f32.to_radians());
            let gem = self.entity(
                &format!("Gem {}", i + 1),
                Transform3D::from_translation(v(at))
                    .with_rotation(tilt)
                    .with_scale(Vec3::splat(0.35)),
            );
            let world = &mut self.app.world;
            world.insert(gem, Gem::default());
            world.insert(
                gem,
                MeshInstance3D {
                    material: Some(path("materials/gem.material.ron")),
                    ..MeshInstance3D::new(MeshPath::Builtin(BuiltinMesh::Cube))
                },
            );
            // 0.4 m round whatever its scale: the cube is scaled 0.35.
            world.insert(gem, Collider3D::sphere(0.4 / 0.35));
            world.insert(gem, Sensor);
            world.insert(gem, Replicated::default().always_relevant());
        }
    }
}
