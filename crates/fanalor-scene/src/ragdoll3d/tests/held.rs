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
