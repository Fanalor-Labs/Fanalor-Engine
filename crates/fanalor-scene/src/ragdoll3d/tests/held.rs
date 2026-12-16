//! What an active ragdoll holds — its joints from IK, its owner's events —
//! and what a scene leaves out: its parts, from a save and the hierarchy.

use fanalor_assets::AssetPath;

use super::*;
use crate::format::{to_scene_file, ComponentRegistry};
use crate::ik3d::Ik3D;
use crate::keyframes::{ClipEventFired, ClipSoundDue, FiredEvents};
use crate::{LookAt3D, TwoBoneIk3D};

fn fallen() -> Figure {
    let mut f = figure();
    f.world.insert(f.owner, ragdoll());
    spawn(&mut f.world, f.owner).expect("spawns");
    f
}

#[test]
fn a_save_and_the_hierarchy_hold_no_part() {
    let f = fallen();
    let registry = ComponentRegistry::with_defaults();
    let file = to_scene_file(&f.world, &registry).expect("saves");

    assert_eq!(file.entities.len(), 7, "the figure and its joints alone");
    let ids: Vec<SceneId> = parts(&f.world)
        .iter()
        .map(|(e, _)| *f.world.get::<SceneId>(*e).expect("an id"))
        .collect();
    assert!(file.entities.iter().all(|record| !ids.contains(&record.id)));
    assert_eq!(crate::hierarchy::roots(&f.world), vec![f.owner]);
}

#[test]
fn ik_on_a_driven_joint_turns_nothing_and_elsewhere_still_does() {
    let mut f = fallen();
    let target = spawn_joint(
        &mut f.world,
        "Target",
        Some(f.owner),
        Vec3::new(0.3, 0.4, 0.3),
    );
    f.world.insert(
        f.foot,
        TwoBoneIk3D {
            target: "Target".to_owned(),
            root: 4,
            ..TwoBoneIk3D::default()
        },
    );
    f.world.insert(
        f.chest,
        LookAt3D {
            target: "Target".to_owned(),
            root: 3,
            ..LookAt3D::default()
        },
    );
    assert_eq!(crate::ik3d::problem(&f.world, f.foot), None);
    assert_eq!(crate::ik3d::problem(&f.world, f.chest), None);
    let joints = [f.thigh, f.shin, f.foot, f.chest];
    let before: Vec<Transform3D> = joints
        .iter()
        .map(|&j| *f.world.get::<Transform3D>(j).expect("a transform"))
        .collect();
    Ik3D::new().apply(&mut f.world);
    let after: Vec<Transform3D> = joints
        .iter()
        .map(|&j| *f.world.get::<Transform3D>(j).expect("a transform"))
        .collect();
    assert_eq!(before, after, "held by the ragdoll");

    // Released, the same IK reaches.
    release(&mut f.world, |_, _| true);
    Ik3D::new().apply(&mut f.world);
    let reached = drawn(&f.world, f.foot).translation;
    let want = drawn(&f.world, target).translation;
    assert!((reached - want).length() < 1e-3, "{reached} {want}");
}

#[test]
fn the_owners_players_fire_nothing_while_it_falls() {
    let mut f = fallen();
    let elsewhere = spawn_joint(&mut f.world, "Elsewhere", None, Vec3::ZERO);
    let clip = AssetPath::new("walk.anim.ron").expect("valid");
    let event = |player| ClipEventFired {
        player,
        clip: clip.clone(),
        name: "step".to_owned(),
        arg: String::new(),
        weight: 1.0,
    };
    let sound = |player| ClipSoundDue {
        player,
        at: None,
        target: String::new(),
        clip: clip.clone(),
        sound: Default::default(),
    };
    let mut fired = FiredEvents::default();
    // On the owner, on a joint under it, and on something else.
    for player in [f.owner, f.hips, elsewhere] {
        fired.events.push(event(player));
        fired.sounds.push(sound(player));
    }
    crate::ragdoll3d::held::quiet(&f.world, &mut fired);

    assert_eq!(fired.events, vec![event(elsewhere)]);
    assert_eq!(fired.sounds, vec![sound(elsewhere)]);

    // Released, nothing is held.
    release(&mut f.world, |_, _| true);
    let mut fired = FiredEvents::default();
    fired.events.push(event(f.owner));
    crate::ragdoll3d::held::quiet(&f.world, &mut fired);
    assert_eq!(fired.events.len(), 1);
}

/// The guide's example (`docs/guide/14-models.md`, "Falling as a
/// ragdoll"), as a scene file writes a component's value.
const GUIDE: &str = r#"(
    bones: [
        (joint: "Import/Hips", shape: Box(half_extents: (0.15, 0.08, 0.1)), mass: 12.0),
        (joint: "Import/Hips/ThighL", shape: Capsule(half_height: 0.21, radius: 0.07),
         offset: (0.0, -0.21, 0.0), mass: 8.0,
         link: Ball(axis: (0.0, -1.0, 0.0), cone_limit: Some(1.05), twist_limit: None)),
        (joint: "Import/Hips/ThighL/ShinL", shape: Capsule(half_height: 0.24, radius: 0.06),
         offset: (0.0, -0.24, 0.0), mass: 4.0,
         link: Hinge(axis: (1.0, 0.0, 0.0), limit: Some((lower: 0.0, upper: 2.4)))),
    ],
)"#;

#[test]
fn a_ragdoll_is_saved_and_read_back_and_the_guide_s_reads() {
    let guide: Ragdoll3D = ron::from_str(GUIDE).expect("the guide's example reads");
    assert_eq!(guide.bones.len(), 3);
    assert!(!guide.active, "off unless written");
    assert_eq!(
        guide.bones[0].link,
        RagdollLink3D::default(),
        "the default link"
    );
    // Every field round-trips through a scene file, the active switch too.
    let mut f = figure();
    let mut written = ragdoll();
    written.active = true;
    written.root = 1;
    written.bones[0].rest = Quat::from_rotation_z(0.2);
    f.world.insert(f.hips, written.clone());
    let registry = ComponentRegistry::with_defaults();
    let file = to_scene_file(&f.world, &registry).expect("saves");
    let mut read = World::new();
    crate::format::from_scene_file(&file, &registry, &mut read).expect("loads");
    let found: Vec<&Ragdoll3D> = read.query::<Ragdoll3D>().map(|(_, r)| r).collect();
    assert_eq!(found, vec![&written]);
}
