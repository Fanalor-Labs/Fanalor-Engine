//! 3D ragdolls (stage 177a): twenty characters of the courtyard's
//! skeleton, each an 11-bone ragdoll, switched on standing and falling
//! onto a floor. Timed as a frame runs them for the first second of the
//! fall — the ragdolls' turn, the physics step, the drive — reported per
//! frame.

use fanalor_assets::Meshes;
use fanalor_ecs::{Entity, World};
use fanalor_physics3d::PhysicsWorld3D;
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::{drawn_matrix_3d, resolve_parents, set_parent};
use fanalor_scene::ik3d::Ik3D;
use fanalor_scene::joint::AngleLimit;
use fanalor_scene::ragdoll3d::{drive, Ragdolls3D};
use fanalor_scene::{
    Collider3D, ColliderShape3D, Name, Ragdoll3D, RagdollBone3D, RagdollLink3D, RagdollPart3D,
    SceneId, Transform3D,
};

use super::{Bench, Outcome};
use crate::harness::{iter_batched, measure};

/// How many ragdolls.
const RAGDOLLS: usize = 20;
/// Bones in each.
const BONES: usize = 11;
/// Frames timed per iteration: the first second of the fall.
const FRAMES: u32 = 60;
const STEP: f32 = 1.0 / 60.0;
const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);

pub(super) fn benches() -> Vec<Bench> {
    vec![Bench::new(
        format!("ragdoll3d/{RAGDOLLS}-ragdolls"),
        15.0,
        |config| {
            let meshes = Meshes::new();
            let (mut world, mut physics, mut ragdolls, owners) = fallen();
            for _ in 0..FRAMES {
                frame(&mut world, &mut physics, &mut ragdolls, &meshes);
            }
            if let Some(why) = not_fallen(&world, &owners) {
                return Outcome::Failed(why);
            }
            measure(
                config,
                FRAMES,
                iter_batched(fallen, |(mut world, mut physics, mut ragdolls, _)| {
                    for _ in 0..FRAMES {
                        frame(&mut world, &mut physics, &mut ragdolls, &meshes);
                    }
                    (world, physics)
                }),
            )
            .into()
        },
    )]
}

/// One frame's ragdoll work: the turn that spawns them, the step, the
/// drive.
fn frame(
    world: &mut World,
    physics: &mut PhysicsWorld3D,
    ragdolls: &mut Ragdolls3D,
    meshes: &Meshes,
) {
    ragdolls.update(world, STEP, &Ik3D::new());
    physics.step_once(world, meshes, GRAVITY, STEP);
    drive(world);
}

type Fall = (World, PhysicsWorld3D, Ragdolls3D, Vec<(Entity, Entity)>);

/// A floor and `RAGDOLLS` characters in a row, each switched on: the
/// first frame spawns their parts. Answers each owner with its hips.
fn fallen() -> Fall {
    let mut world = World::new();
    let floor = world.spawn();
    world.insert(
        floor,
        Transform3D::from_translation(Vec3::new(0.0, -0.5, 0.0)),
    );
    world.insert(floor, Collider3D::cuboid(Vec3::new(40.0, 0.5, 10.0)));
    let owners = (0..RAGDOLLS)
        .map(|n| character(&mut world, Vec3::new(n as f32 * 1.5 - 15.0, 0.0, 0.0)))
        .collect();
    resolve_parents(&mut world);
    (world, PhysicsWorld3D::new(), Ragdolls3D::new(), owners)
}

fn joint(world: &mut World, name: &str, parent: Entity, at: Vec3) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Name::new(name));
    world.insert(e, Transform3D::from_translation(at));
    set_parent(world, e, parent).expect("a plain reparent");
    e
}

/// The courtyard character's skeleton at `at`, standing, its ragdoll on.
/// Answers the owner and its hips.
fn character(world: &mut World, at: Vec3) -> (Entity, Entity) {
    let owner = world.spawn();
    world.insert(owner, SceneId::new());
    world.insert(owner, Name::new("Character"));
    world.insert(owner, Transform3D::from_translation(at));
    let hips = joint(world, "Hips", owner, Vec3::new(0.0, 0.95, 0.0));
    let spine = joint(world, "Spine", hips, Vec3::new(0.0, 0.07, 0.0));
    joint(world, "Head", spine, Vec3::new(0.0, 0.44, 0.0));
    for (side, x) in [("L", 1.0), ("R", -1.0)] {
        let arm = joint(
            world,
            &format!("UpperArm{side}"),
            spine,
            Vec3::new(0.24 * x, 0.4, 0.0),
        );
        joint(
            world,
            &format!("Forearm{side}"),
            arm,
            Vec3::new(0.0, -0.28, 0.0),
        );
        let thigh = joint(
            world,
            &format!("Thigh{side}"),
            hips,
            Vec3::new(0.09 * x, -0.05, 0.0),
        );
        joint(
            world,
            &format!("Shin{side}"),
            thigh,
            Vec3::new(0.0, -0.42, 0.0),
        );
    }
    world.insert(
        owner,
        Ragdoll3D {
            bones: bones(),
            active: true,
            ..Ragdoll3D::default()
        },
    );
    (owner, hips)
}

/// The core acceptance test's ragdoll (`fanalor-core/tests/ragdoll3d`).
fn bones() -> Vec<RagdollBone3D> {
    let limit = |degrees: f32| AngleLimit {
        lower: -degrees.to_radians(),
        upper: degrees.to_radians(),
    };
    let ball = |axis: Vec3, cone: f32, twist: f32| RagdollLink3D::Ball {
        axis,
        cone_limit: Some(cone.to_radians()),
        twist_limit: Some(limit(twist)),
    };
    let hinge = |lower: f32, upper: f32| RagdollLink3D::Hinge {
        axis: Vec3::X,
        limit: Some(AngleLimit {
            lower: lower.to_radians(),
            upper: upper.to_radians(),
        }),
    };
    let capsule = |joint: String, length: f32, radius: f32, mass: f32, link| RagdollBone3D {
        joint,
        shape: ColliderShape3D::Capsule {
            half_height: length / 2.0,
            radius,
        },
        offset: Vec3::new(0.0, -length / 2.0, 0.0),
        mass,
        link,
        ..RagdollBone3D::default()
    };
    let mut bones = vec![
        RagdollBone3D {
            joint: "Hips".to_owned(),
            shape: ColliderShape3D::Box {
                half_extents: Vec3::new(0.15, 0.08, 0.1),
            },
            mass: 12.0,
            ..RagdollBone3D::default()
        },
        RagdollBone3D {
            joint: "Hips/Spine".to_owned(),
            shape: ColliderShape3D::Box {
                half_extents: Vec3::new(0.16, 0.2, 0.1),
            },
            offset: Vec3::new(0.0, 0.2, 0.0),
            mass: 20.0,
            link: ball(Vec3::Y, 30.0, 20.0),
            ..RagdollBone3D::default()
        },
        RagdollBone3D {
            joint: "Hips/Spine/Head".to_owned(),
            shape: ColliderShape3D::Sphere { radius: 0.11 },
            offset: Vec3::new(0.0, 0.12, 0.0),
            mass: 5.0,
            link: ball(Vec3::Y, 40.0, 45.0),
            ..RagdollBone3D::default()
        },
    ];
    for side in ["L", "R"] {
        let arm = format!("Hips/Spine/UpperArm{side}");
        bones.push(capsule(
            arm.clone(),
            0.28,
            0.05,
            2.5,
            ball(Vec3::NEG_Y, 80.0, 40.0),
        ));
        bones.push(capsule(
            format!("{arm}/Forearm{side}"),
            0.28,
            0.045,
            1.5,
            hinge(-140.0, 0.0),
        ));
        let thigh = format!("Hips/Thigh{side}");
        bones.push(capsule(
            thigh.clone(),
            0.42,
            0.07,
            8.0,
            ball(Vec3::NEG_Y, 60.0, 20.0),
        ));
        bones.push(capsule(
            format!("{thigh}/Shin{side}"),
            0.48,
            0.06,
            4.0,
            hinge(0.0, 140.0),
        ));
    }
    bones
}

/// Why the frames did not do their work: a ragdoll short of parts, or
/// whose hips were not driven down.
fn not_fallen(world: &World, owners: &[(Entity, Entity)]) -> Option<String> {
    let parts = world.component_count::<RagdollPart3D>();
    if parts != RAGDOLLS * BONES {
        return Some(format!("{parts} parts, not {}", RAGDOLLS * BONES));
    }
    owners.iter().find_map(|&(_, hips)| {
        let y = drawn_matrix_3d(world, hips).w_axis.y;
        (y > 0.85).then(|| format!("hips still {y} m up after a second"))
    })
}
