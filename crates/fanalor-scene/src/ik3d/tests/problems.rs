//! What stops a solve, said, with nothing moved; and the defaults.

use fanalor_ecs::World;
use fanalor_render::glam::Vec3;

use super::look::looker;
use super::*;
use crate::hierarchy::set_parent;
use crate::Transform3D;

#[test]
fn a_problem_is_said_and_nothing_moves() {
    // No parent: the tip alone.
    let mut world = World::new();
    let tip = spawn(&mut world, "Foot", Transform3D::default());
    world.insert(tip, TwoBoneIk3D::default());
    assert_eq!(problem(&world, tip), Some(IkProblem3D::NoParent));

    // No grandparent: a tip under one joint.
    let mid = spawn(&mut world, "Shin", Transform3D::default());
    set_parent(&mut world, tip, mid).expect("a plain reparent");
    assert_eq!(problem(&world, tip), Some(IkProblem3D::NoGrandparent));

    // No target: a whole limb, its target's path naming nothing.
    let mut rig = Rig::new(Transform3D::default());
    rig.ik().target = "nowhere".to_owned();
    let before = rig.rotations();
    rig.solve();
    assert_eq!(
        problem(&rig.world, rig.joints[2]),
        Some(IkProblem3D::NoTarget)
    );
    assert_eq!(rig.rotations(), before, "nothing moved");
    // A pole named and missing, the hierarchy too shallow, a target under
    // the limb.
    rig.ik().target = "target".to_owned();
    rig.ik().pole = Some("nowhere".to_owned());
    assert_eq!(
        problem(&rig.world, rig.joints[2]),
        Some(IkProblem3D::NoPole)
    );
    rig.ik().pole = None;
    rig.ik().root = 9;
    assert_eq!(
        problem(&rig.world, rig.joints[2]),
        Some(IkProblem3D::NoRoot)
    );
    rig.ik().root = 3;
    set_parent(&mut rig.world, rig.target, rig.joints[1]).expect("a plain reparent");
    rig.ik().target = "Thigh/Shin/target".to_owned();
    assert_eq!(
        problem(&rig.world, rig.joints[2]),
        Some(IkProblem3D::MovesWithJoints)
    );
    rig.solve();
    assert_eq!(rig.rotations(), before, "nothing moved");
    assert!(problem(&rig.world, rig.root).is_none(), "no IK, no problem");

    // A look-at with no target, and one looking at itself.
    let (mut world, head, _) = looker(60.0);
    world.get_mut::<LookAt3D>(head).expect("a look").target = "gone".to_owned();
    assert_eq!(problem(&world, head), Some(IkProblem3D::NoTarget));
    world.get_mut::<LookAt3D>(head).expect("a look").target = "Head".to_owned();
    assert_eq!(problem(&world, head), Some(IkProblem3D::MovesWithJoints));
    // A forward of no length: said, and the head left as it was.
    world.get_mut::<LookAt3D>(head).expect("a look").target = "target".to_owned();
    world.get_mut::<LookAt3D>(head).expect("a look").forward = Vec3::ZERO;
    assert_eq!(problem(&world, head), Some(IkProblem3D::NoForward));
    let still = *world.get::<Transform3D>(head).expect("a joint");
    Ik3D::new().apply(&mut world);
    assert_eq!(*world.get::<Transform3D>(head).expect("a joint"), still);
    world.get_mut::<LookAt3D>(head).expect("a look").forward = Vec3::NAN;
    assert_eq!(problem(&world, head), Some(IkProblem3D::NoForward));
    for kind in [
        IkProblem3D::NoParent,
        IkProblem3D::NoTarget,
        IkProblem3D::NoForward,
    ] {
        assert!(!kind.describe().is_empty());
    }
}

#[test]
fn defaults_fill_in_a_short_file() {
    let ik: TwoBoneIk3D = ron::from_str("(target:\"FootTargetL\")").expect("defaults fill in");
    assert_eq!(
        (ik.root, ik.weight, ik.enabled, ik.pole),
        (3, 1.0, true, None)
    );
    let look: LookAt3D = ron::from_str("(limit_degrees:60.0)").expect("defaults fill in");
    assert_eq!(
        (look.forward, look.root, look.weight),
        (Vec3::NEG_Z, 1, 1.0)
    );
}
