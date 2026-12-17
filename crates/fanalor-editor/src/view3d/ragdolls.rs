//! A selected ragdoll's bodies and links drawn over the 3D view (stage
//! 177b): each bone's shape as the collider outlines draw a collider
//! ([`fanalor_physics3d::outline`], [`super::colliders`]) and each link as
//! the joint gizmo draws a `Joint3D` ([`super::joints`]) — where the parts
//! would be spawned for the joints as they are drawn now, so the same
//! lines follow a fall in play. Godot draws a `PhysicalBone3D`'s shape and
//! joint the same way; Unreal's Physics Asset editor its bodies and
//! constraints.

use fanalor_assets::Meshes;
use fanalor_ecs::{Entity, World};
use fanalor_physics3d::outline::shape_edges;
use fanalor_scene::ragdoll3d::layout;
use fanalor_scene::{Ragdoll3D, Transform3D};

use super::colliders::SOLID;
use super::joints;
use super::overlays::Segment3D;

/// The lines of every selected entity's ragdoll: its bodies' outlines and
/// its links' gizmos. Nothing for one that would not fall (the inspector
/// says why).
pub fn segments(
    world: &World,
    selected: impl IntoIterator<Item = Entity>,
    meshes: &Meshes,
) -> Vec<Segment3D> {
    let mut out = Vec::new();
    for owner in selected {
        let Some(ragdoll) = world.get::<Ragdoll3D>(owner) else {
            continue;
        };
        let Ok(laid) = layout(world, owner) else {
            continue;
        };
        for each in &laid {
            let shape = &ragdoll.bones[each.bone].shape;
            out.extend(
                shape_edges(shape, &each.at, meshes)
                    .into_iter()
                    .map(|(a, b)| (a, b, SOLID)),
            );
            if let (Some(parent), Some(link)) = (each.parent, &each.link) {
                let a = unscaled(&each.at);
                let b = unscaled(&laid[parent].at);
                out.extend(joints::between(link, &a, &b));
            }
        }
    }
    out
}

/// `at` as the solver places a body: its translation and turn.
fn unscaled(at: &Transform3D) -> Transform3D {
    Transform3D {
        translation: at.translation,
        rotation: at.rotation,
        ..Transform3D::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_render::glam::Vec3;
    use fanalor_scene::hierarchy::set_parent;
    use fanalor_scene::{ColliderShape3D, Name, RagdollBone3D, SceneId};

    fn joint(world: &mut World, name: &str, parent: Option<Entity>, at: Vec3) -> Entity {
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        world.insert(entity, Name::new(name));
        world.insert(entity, Transform3D::from_translation(at));
        if let Some(parent) = parent {
            set_parent(world, entity, parent).expect("a plain reparent");
        }
        entity
    }

    #[test]
    fn a_ragdoll_draws_each_bone_s_shape_and_its_links_where_its_joints_are() {
        let mut world = World::new();
        let model = joint(&mut world, "Model", None, Vec3::new(1.0, 0.0, 0.0));
        let hips = joint(&mut world, "Hips", Some(model), Vec3::new(0.0, 1.0, 0.0));
        joint(&mut world, "Thigh", Some(hips), Vec3::new(0.1, -0.1, 0.0));
        let boxed = RagdollBone3D {
            joint: "Hips".to_owned(),
            shape: ColliderShape3D::Box {
                half_extents: Vec3::splat(0.1),
            },
            ..RagdollBone3D::default()
        };
        let ball = RagdollBone3D {
            joint: "Hips/Thigh".to_owned(),
            ..RagdollBone3D::default()
        };
        world.insert(
            model,
            Ragdoll3D {
                bones: vec![boxed, ball],
                ..Ragdoll3D::default()
            },
        );
        let meshes = Meshes::new();

        let lines = segments(&world, [model], &meshes);

        let shapes: Vec<_> = lines.iter().filter(|s| s.2 == SOLID).collect();
        let links = lines.len() - shapes.len();
        assert!(shapes.len() > 12, "a box's 12 edges and a ball's circles");
        // The box round the hips' joint, at (1, 1, 0).
        assert!(shapes
            .iter()
            .take(12)
            .all(|(a, _, _)| (*a - Vec3::new(1.0, 1.0, 0.0)).abs().max_element() < 0.1 + 1e-5));
        assert!(links > 0, "the thigh's ball to the hips");
        // A world with no ragdoll on the selection draws nothing; nor does
        // one that would not fall.
        assert!(segments(&world, [hips], &meshes).is_empty());
        world.get_mut::<Ragdoll3D>(model).expect("a ragdoll").bones[1].joint = "Nowhere".to_owned();
        assert!(segments(&world, [model], &meshes).is_empty());
    }
}
