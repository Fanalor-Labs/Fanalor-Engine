//! Stage 177a's ragdoll on a world of bare joints: where the parts are
//! spawned and how they are linked (`tests/spawn.rs`), the drive and the
//! release (`tests/drive.rs`), what an active one holds and what a scene
//! leaves out (`tests/held.rs`). What they share is here.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};

use super::*;
use crate::collider3d::ColliderShape3D;
use crate::hierarchy::{drawn_matrix_3d, set_parent};
use crate::joint::AngleLimit;
use crate::{Name, SceneId};

mod drive;
mod held;
mod spawn;

pub(super) fn spawn_joint(
    world: &mut World,
    name: &str,
    parent: Option<Entity>,
    at: Vec3,
) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Name::new(name));
    world.insert(entity, Transform3D::from_translation(at));
    if let Some(parent) = parent {
        set_parent(world, entity, parent).expect("a plain reparent");
    }
    entity
}

/// A little figure: `Figure` at x = 2, then `Hips` 1 m up with `Spine`
/// over it (a `Chest` over that) and a leg — `Thigh`, `Shin`, `Foot` —
/// under it.
pub(super) struct Figure {
    pub(super) world: World,
    pub(super) owner: Entity,
    pub(super) hips: Entity,
    pub(super) spine: Entity,
    pub(super) chest: Entity,
    pub(super) thigh: Entity,
    pub(super) shin: Entity,
    pub(super) foot: Entity,
}

pub(super) fn figure() -> Figure {
    let mut world = World::new();
    let owner = spawn_joint(&mut world, "Figure", None, Vec3::new(2.0, 0.0, 0.0));
    let hips = spawn_joint(&mut world, "Hips", Some(owner), Vec3::new(0.0, 1.0, 0.0));
    let spine = spawn_joint(&mut world, "Spine", Some(hips), Vec3::new(0.0, 0.1, 0.0));
    let chest = spawn_joint(&mut world, "Chest", Some(spine), Vec3::new(0.0, 0.3, 0.0));
    let thigh = spawn_joint(&mut world, "Thigh", Some(hips), Vec3::new(0.1, -0.05, 0.0));
    let shin = spawn_joint(&mut world, "Shin", Some(thigh), Vec3::new(0.0, -0.45, 0.0));
    let foot = spawn_joint(&mut world, "Foot", Some(shin), Vec3::new(0.0, -0.42, 0.0));
    Figure {
        world,
        owner,
        hips,
        spine,
        chest,
        thigh,
        shin,
        foot,
    }
}

/// A capsule laid down `length` of bone, hanging from its joint.
pub(super) fn capsule(path: &str, length: f32) -> RagdollBone3D {
    RagdollBone3D {
        joint: path.to_owned(),
        shape: ColliderShape3D::Capsule {
            half_height: length / 2.0,
            radius: 0.05,
        },
        offset: Vec3::new(0.0, -length / 2.0, 0.0),
        mass: 3.0,
        ..RagdollBone3D::default()
    }
}

/// Four bones on the figure: a box on the hips (the root bone), one on
/// the chest — `Spine` between them has none — a ball-linked thigh and a
/// hinged shin.
pub(super) fn ragdoll() -> Ragdoll3D {
    Ragdoll3D {
        bones: vec![
            // Children before parents in the list: the spawn sorts.
            RagdollBone3D {
                link: RagdollLink3D::Hinge {
                    axis: Vec3::X,
                    limit: Some(AngleLimit {
                        lower: 0.0,
                        upper: 2.0,
                    }),
                },
                ..capsule("Hips/Thigh/Shin", 0.42)
            },
            capsule("Hips/Thigh", 0.45),
            RagdollBone3D {
                joint: "Hips".to_owned(),
                shape: ColliderShape3D::Box {
                    half_extents: Vec3::new(0.15, 0.08, 0.1),
                },
                mass: 10.0,
                ..RagdollBone3D::default()
            },
            RagdollBone3D {
                joint: "Hips/Spine/Chest".to_owned(),
                shape: ColliderShape3D::Box {
                    half_extents: Vec3::new(0.18, 0.2, 0.1),
                },
                offset: Vec3::new(0.0, 0.2, 0.0),
                rotation: Quat::from_rotation_y(0.3),
                mass: 20.0,
                link: RagdollLink3D::Fixed,
                ..RagdollBone3D::default()
            },
        ],
        ..Ragdoll3D::default()
    }
}

/// Where `entity` is drawn, as a transform.
pub(super) fn drawn(world: &World, entity: Entity) -> Transform3D {
    Transform3D::from_matrix(drawn_matrix_3d(world, entity))
}

/// Every part in `world`, with its mark.
pub(super) fn parts(world: &World) -> Vec<(Entity, RagdollPart3D)> {
    world
        .query::<RagdollPart3D>()
        .map(|(entity, part)| (entity, *part))
        .collect()
}

/// The part driving `joint`.
pub(super) fn part_of(world: &World, joint: Entity) -> Entity {
    parts(world)
        .into_iter()
        .find(|(_, part)| part.joint == joint)
        .map(|(entity, _)| entity)
        .expect("a part drives it")
}
