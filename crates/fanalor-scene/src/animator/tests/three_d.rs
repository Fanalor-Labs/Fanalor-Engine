//! The animator over 3D properties: a blend tree mixing turns, a
//! crossfade between them taking the short way round, and a layer masked
//! to a limb — each as the 2D machine does it, on a `Transform3D`.

use fanalor_render::glam::{Quat, Vec3};
use fanalor_testkit::rotation_apart;

use super::*;
use crate::hierarchy::{resolve_parents, set_parent};
use crate::{Name, SceneId, Transform3D};

/// A looping clip holding the hero turned `degrees` about Y and `y` up,
/// and its `arm` turned `arm` degrees about X.
fn held(degrees: f32, y: f32, arm: f32) -> String {
    let q = Quat::from_rotation_y(degrees.to_radians());
    let a = Quat::from_rotation_x(arm.to_radians());
    format!(
        "(looping: true, length: 1.0, tracks: [
            (property: Rotation3D, keys: [(time: 0.0, value: Quat(({}, {}, {}, {})))]),
            (property: Translation3D, keys: [(time: 0.0, value: Vec3((0.0, {y}, 0.0)))]),
            (target: \"arm\", property: Rotation3D, keys: [(time: 0.0, value: Quat(({}, {}, {}, {})))]),
        ])",
        q.x, q.y, q.z, q.w, a.x, a.y, a.z, a.w
    )
}

const MACHINE: &str = r#"(
    parameters: [(name: "lean", value: Float(0.0)), (name: "go", value: Bool(false))],
    start: "lean",
    states: [
        (name: "lean", tree: Blend1D(parameter: "lean", children: [
            (threshold: 0.0, clip: Path("still.anim.ron")),
            (threshold: 1.0, clip: Path("left.anim.ron")),
        ])),
        (name: "back", clip: Path("back.anim.ron")),
    ],
    transitions: [
        (from: Some("lean"), to: "back", conditions: [If("go")], duration: 1.0),
    ],
    layers: [(
        name: "arm",
        mask: ["arm"],
        states: [(name: "raise", clip: Path("raise.anim.ron"))],
    )],
)"#;

fn rig() -> (Rig, Entity) {
    let clips = [
        ("still", held(0.0, 0.0, 0.0)),
        ("left", held(90.0, 2.0, 0.0)),
        // 350°: ten degrees the other way, which a crossfade must take.
        ("back", held(-10.0, 0.0, 0.0)),
        ("raise", held(180.0, 9.0, 60.0)),
    ];
    let clips: Vec<(&str, &str)> = clips.iter().map(|(n, t)| (*n, t.as_str())).collect();
    let mut rig = Rig::with_clips(MACHINE, &clips);
    rig.world.remove::<Transform2D>(rig.hero);
    rig.world.insert(rig.hero, Transform3D::default());
    rig.world.insert(rig.hero, SceneId::new());
    let arm = rig.world.spawn();
    rig.world.insert(arm, SceneId::new());
    rig.world.insert(arm, Name::new("arm"));
    rig.world.insert(arm, Transform3D::default());
    set_parent(&mut rig.world, arm, rig.hero).expect("a plain reparent");
    resolve_parents(&mut rig.world);
    (rig, arm)
}

fn transform(rig: &Rig, entity: Entity) -> Transform3D {
    *rig.world.get::<Transform3D>(entity).expect("a transform")
}

fn yaw(degrees: f32) -> Quat {
    Quat::from_rotation_y(degrees.to_radians())
}

#[test]
fn a_blend_tree_mixes_3d_turns_and_moves_by_its_parameter() {
    let (mut rig, _) = rig();
    for (lean, degrees, y) in [(0.0, 0.0, 0.0), (0.5, 45.0, 1.0), (1.0, 90.0, 2.0)] {
        rig.animator().set_float("lean", lean);
        rig.frame(0.1);
        let t = transform(&rig, rig.hero);
        assert!(
            rotation_apart(t.rotation, yaw(degrees)) < 1e-4,
            "lean {lean}: {:?}",
            t.rotation
        );
        assert!((t.translation - Vec3::new(0.0, y, 0.0)).length() < 1e-4);
    }
}

#[test]
fn a_crossfade_between_3d_states_slerps_the_short_way() {
    let (mut rig, _) = rig();
    rig.frame(0.0);
    rig.animator().set_bool("go", true);
    rig.frame(0.5);
    assert_eq!(rig.state().as_deref(), Some("back"));
    // Half way from 0° to −10°: −5°, not 175°.
    let turn = transform(&rig, rig.hero).rotation;
    assert!(rotation_apart(turn, yaw(-5.0)) < 1e-4, "{turn:?}");
    assert!(turn.is_normalized());
    rig.frame(0.5);
    let turn = transform(&rig, rig.hero).rotation;
    assert!(rotation_apart(turn, yaw(-10.0)) < 1e-4, "{turn:?}");
}

#[test]
fn a_layer_masked_to_the_arm_turns_it_and_leaves_the_hero_to_the_machine() {
    let (mut rig, arm) = rig();
    rig.frame(0.1);
    let hero = transform(&rig, rig.hero);
    assert!(
        rotation_apart(hero.rotation, Quat::IDENTITY) < 1e-5,
        "masked out"
    );
    assert_eq!(hero.translation, Vec3::ZERO, "masked out");
    let arm = transform(&rig, arm).rotation;
    assert!(
        rotation_apart(arm, Quat::from_rotation_x(60f32.to_radians())) < 1e-4,
        "the layer's: {arm:?}"
    );
}
