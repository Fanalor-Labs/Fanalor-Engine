//! The selection's skeletons drawn over the view: for each skinned mesh on
//! a selected entity or under it, a line from each joint to the joint it
//! hangs from, and a small cross at every joint — Godot's `Skeleton3D`
//! gizmo, Unity's bone renderer. Drawn at the joints' current pose, so a
//! playing walk moves them; a joint whose path names nothing draws
//! nothing (the inspector says which).

use std::collections::{HashMap, HashSet};

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::{self, parent_of, world_matrix_3d};
use fanalor_scene::keyframes::target::Children;
use fanalor_scene::skin3d::skin_root;
use fanalor_scene::Skin3D;

use super::overlays::Segment3D;

/// A bone's line: Godot's bone orange.
pub const BONE: [u8; 4] = [255, 180, 60, 230];

/// Half a joint's cross, metres.
const CROSS: f32 = 0.04;

/// The bones of every skin on `selected` and under them, once each.
pub fn segments(world: &World, selected: impl IntoIterator<Item = Entity>) -> Vec<Segment3D> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    // Every joint path read through one index of the hierarchy, made when
    // the first skin is found — as the draw list reads them.
    let mut children = None;
    for root in selected.into_iter().filter(|&e| world.is_alive(e)) {
        let subtree = std::iter::once(root).chain(hierarchy::descendants(world, root));
        for entity in subtree {
            if !seen.insert(entity) {
                continue;
            }
            if let Some(skin) = world.get::<Skin3D>(entity) {
                let children = children.get_or_insert_with(|| Children::of(world));
                bones(world, children, entity, skin, &mut out);
            }
        }
    }
    out
}

/// `skin`'s bones on `entity`: each found joint to its nearest ancestor
/// among the skin's joints, and its cross.
fn bones(
    world: &World,
    children: &Children,
    entity: Entity,
    skin: &Skin3D,
    out: &mut Vec<Segment3D>,
) {
    let Some(root) = skin_root(world, entity, skin) else {
        return;
    };
    let joints: HashMap<Entity, Vec3> = skin
        .joints
        .iter()
        .filter_map(|path| children.resolve(world, root, path))
        .map(|joint| (joint, world_matrix_3d(world, joint).translation.into()))
        .collect();
    for (&joint, &at) in &joints {
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            out.push((at - axis * CROSS, at + axis * CROSS, BONE));
        }
        // A cycle cannot be made through the hierarchy, but bound the walk.
        let mut up = parent_of(world, joint);
        for _ in 0..world.entity_count() {
            let Some(parent) = up else {
                break;
            };
            if let Some(&from) = joints.get(&parent) {
                out.push((from, at, BONE));
                break;
            }
            up = parent_of(world, parent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_scene::{Name, SceneId, Transform3D};

    fn named(world: &mut World, name: &str, parent: Option<Entity>, at: Vec3) -> Entity {
        let e = world.spawn();
        world.insert(e, SceneId::new());
        world.insert(e, Name::new(name));
        world.insert(e, Transform3D::from_translation(at));
        if let Some(parent) = parent {
            hierarchy::set_parent(world, e, parent).expect("a plain reparent");
        }
        e
    }

    #[test]
    fn a_selected_skin_draws_a_bone_from_each_joint_to_its_parent_joint() {
        let mut world = World::new();
        let rig = named(&mut world, "Rig", None, Vec3::ZERO);
        let hip = named(&mut world, "Hip", Some(rig), Vec3::new(0.0, 1.0, 0.0));
        // Between the joints, not one of them: the bone skips it.
        let spacer = named(&mut world, "Spacer", Some(hip), Vec3::ZERO);
        named(&mut world, "Knee", Some(spacer), Vec3::new(0.0, -0.5, 0.0));
        let leg = named(&mut world, "Leg", Some(rig), Vec3::ZERO);
        world.insert(
            leg,
            Skin3D {
                root: 1,
                joints: vec!["Hip".into(), "Hip/Spacer/Knee".into(), "Lost".into()],
                inverse_binds: Vec::new(),
            },
        );
        hierarchy::resolve_parents(&mut world);

        // Selecting the rig finds the skin under it.
        let segments = segments(&world, [rig, leg]);
        // Two joints found, a cross each, and one bone between them.
        assert_eq!(segments.len(), 2 * 3 + 1);
        let bone = Vec3::new(0.0, 1.0, 0.0)..Vec3::new(0.0, 0.5, 0.0);
        assert!(segments
            .iter()
            .any(|s| (s.0, s.1) == (bone.start, bone.end)));
        assert!(segments.iter().all(|s| s.2 == BONE));
        assert!(super::segments(&world, []).is_empty());
    }
}
