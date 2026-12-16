//! A selected joint's IK drawn over the view (stage 176): a two-bone
//! limb's chain from its root joint through its middle to its tip, a cross
//! at its target and a line to it, and its pole's cross with the line from
//! the middle joint that points at it; a look-at's forward and its line to
//! its target. Godot's `TwoBoneIK3D` and Unity's Animation Rigging draw
//! their chains and targets the same way. At the drawn pose, so a playing
//! limb is seen solved; one that cannot solve draws nothing (the
//! inspector says why).

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::drawn_matrix_3d;
use fanalor_scene::ik3d::{look_at, two_bone};
use fanalor_scene::LookAt3D;

use super::overlays::Segment3D;

/// The chain: a pale green, apart from the bones' orange.
pub const CHAIN: [u8; 4] = [120, 230, 140, 230];

/// A target, and the line to it.
pub const TARGET: [u8; 4] = [255, 90, 90, 230];

/// A pole, and the line to it.
pub const POLE: [u8; 4] = [90, 170, 255, 230];

/// Half a target's or a pole's cross, metres.
const CROSS: f32 = 0.06;

/// How long a look-at's forward is drawn, metres.
const FORWARD: f32 = 0.5;

/// The lines of the IK on `entity`: none when it has none, or what it has
/// cannot solve.
pub fn segments(world: &World, entity: Entity) -> Vec<Segment3D> {
    let mut out = Vec::new();
    let at = |e: Entity| drawn_matrix_3d(world, e).transform_point3(Vec3::ZERO);
    if let Some(Ok(limb)) = two_bone::limb(world, entity) {
        let (base, mid, tip) = (at(limb.base), at(limb.mid), at(limb.tip));
        out.push((base, mid, CHAIN));
        out.push((mid, tip, CHAIN));
        let target = at(limb.target);
        cross(&mut out, target, TARGET);
        out.push((tip, target, faint(TARGET)));
        if let Some(pole) = limb.pole.map(at) {
            cross(&mut out, pole, POLE);
            out.push((mid, pole, faint(POLE)));
        }
    }
    if let (Some(Ok(target)), Some(look)) =
        (look_at::aim(world, entity), world.get::<LookAt3D>(entity))
    {
        let joint = drawn_matrix_3d(world, entity);
        let origin = joint.transform_point3(Vec3::ZERO);
        if let Some(forward) = joint.matrix3.mul_vec3(look.forward).try_normalize() {
            out.push((origin, origin + forward * FORWARD, CHAIN));
        }
        let target = at(target);
        cross(&mut out, target, TARGET);
        out.push((origin, target, faint(TARGET)));
    }
    out.retain(|(a, b, _)| a.is_finite() && b.is_finite());
    out
}

/// Three short lines through `at`.
fn cross(out: &mut Vec<Segment3D>, at: Vec3, colour: [u8; 4]) {
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        out.push((at - axis * CROSS, at + axis * CROSS, colour));
    }
}

/// `colour` at half its alpha.
fn faint(colour: [u8; 4]) -> [u8; 4] {
    [colour[0], colour[1], colour[2], colour[3] / 2]
}

#[cfg(test)]
mod tests {
    use fanalor_scene::hierarchy::set_parent;
    use fanalor_scene::{Name, SceneId, Transform3D, TwoBoneIk3D};

    use super::*;

    fn named(world: &mut World, name: &str, parent: Option<Entity>, at: Vec3) -> Entity {
        let e = world.spawn();
        world.insert(e, SceneId::new());
        world.insert(e, Name::new(name));
        world.insert(e, Transform3D::from_translation(at));
        if let Some(parent) = parent {
            set_parent(world, e, parent).expect("a plain reparent");
        }
        e
    }

    #[test]
    fn a_selected_limb_draws_its_chain_target_and_pole() {
        let mut world = World::new();
        let rig = named(&mut world, "Rig", None, Vec3::ZERO);
        let thigh = named(&mut world, "Thigh", Some(rig), Vec3::new(0.0, 1.0, 0.0));
        let shin = named(&mut world, "Shin", Some(thigh), Vec3::new(0.0, -0.45, 0.0));
        let foot = named(&mut world, "Foot", Some(shin), Vec3::new(0.0, -0.42, 0.0));
        named(&mut world, "target", Some(rig), Vec3::new(0.2, 0.1, 0.3));
        named(&mut world, "pole", Some(rig), Vec3::new(0.0, 0.6, 2.0));
        world.insert(
            foot,
            TwoBoneIk3D {
                pole: Some("pole".to_owned()),
                ..TwoBoneIk3D::default()
            },
        );
        let lines = segments(&world, foot);
        // Two of chain, a cross and a line to the target, the same to the pole.
        assert_eq!(lines.len(), 2 + 4 + 4, "{lines:?}");
        let chain: Vec<_> = lines.iter().filter(|l| l.2 == CHAIN).collect();
        assert_eq!(chain[0].0, Vec3::new(0.0, 1.0, 0.0));
        assert!((chain[1].1 - Vec3::new(0.0, 0.13, 0.0)).length() < 1e-6);
        // The shin has no IK; a limb whose target names nothing draws nothing.
        assert!(segments(&world, shin).is_empty());
        world.get_mut::<TwoBoneIk3D>(foot).expect("IK").target = "gone".to_owned();
        assert!(segments(&world, foot).is_empty());
    }

    #[test]
    fn a_selected_look_draws_its_forward_and_target() {
        let mut world = World::new();
        let rig = named(&mut world, "Rig", None, Vec3::ZERO);
        let head = named(&mut world, "Head", Some(rig), Vec3::new(0.0, 1.6, 0.0));
        named(&mut world, "target", Some(rig), Vec3::new(1.0, 1.6, 0.0));
        world.insert(head, LookAt3D::default());
        let lines = segments(&world, head);
        assert_eq!(lines.len(), 1 + 3 + 1);
        assert_eq!(lines[0].1, Vec3::new(0.0, 1.6, -FORWARD));
    }
}
