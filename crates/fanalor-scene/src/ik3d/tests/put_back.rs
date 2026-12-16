//! What a frame's IK wrote is put back before the next frame's clips —
//! and only what is still as it left it: a rotation a game or the editor
//! set after the solve stays.

use fanalor_render::glam::Quat;

use super::*;
use crate::Transform3D;

#[test]
fn a_rotation_set_after_the_solve_is_kept_and_the_rest_put_back() {
    let mut rig = Rig::new(Transform3D::default());
    let clip = rig.rotations();
    let mut ik = Ik3D::new();
    ik.apply(&mut rig.world);
    let solved = rig.rotations();
    assert!((0..3).all(|i| apart(solved[i], clip[i]) > 1e-2 || i == 2));
    // A game (or the editor's gizmo) turns the thigh after the solve.
    let set = Quat::from_rotation_z(0.3);
    rig.world
        .get_mut::<Transform3D>(rig.joints[0])
        .expect("a joint")
        .rotation = set;
    ik.put_back(&mut rig.world);
    let now = rig.rotations();
    assert_eq!(now[0], set, "the thigh kept what was set");
    assert_eq!(now[1], clip[1], "the shin put back");
    assert_eq!(now[2], clip[2], "the foot as it was");
}
