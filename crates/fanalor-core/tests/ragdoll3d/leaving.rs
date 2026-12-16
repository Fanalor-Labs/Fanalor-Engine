//! Acceptance 4: a ragdoll leaves nothing — switched off, its owner
//! despawned, switched on and off a hundred times, or saved mid-fall —
//! and one whose joint goes lets its parts go.

use fanalor_core::Headless;
use fanalor_scene::format::to_scene_file;
use fanalor_scene::hierarchy::{despawn_recursive, roots};
use fanalor_scene::keyframes::target::paths;
use fanalor_scene::{Joint3D, RagdollPart3D, SceneId, Transform3D};

use crate::rig::{self, IDLE, RUN, STEP};

#[test]
fn acceptance_4a_switched_off_its_parts_go_that_frame_and_the_clip_poses_the_next() {
    // The same character twice, in step: one falls a second and gets up,
    // the other only ever plays its clip.
    let mut sessions = [0, 1].map(|_| {
        let mut app = rig::app();
        let owner = rig::character(&mut app, Transform3D::default(), RUN);
        (Headless::new(app), owner)
    });
    for (session, _) in &mut sessions {
        session.step(30, STEP);
    }
    let [(falls, owner), (plays, other)] = &mut sessions;
    rig::set_active(falls.world_mut(), *owner, true);
    for _ in 0..60 {
        falls.step(1, STEP);
        plays.step(1, STEP);
    }
    assert_eq!(rig::parts(falls.world(), *owner).len(), 11);
    rig::set_active(falls.world_mut(), *owner, false);
    falls.step(1, STEP);
    plays.step(1, STEP);
    assert_eq!(
        falls.world().component_count::<RagdollPart3D>(),
        0,
        "4a: no part the frame it is switched off"
    );
    falls.step(1, STEP);
    plays.step(1, STEP);
    let joints = paths(falls.world(), *owner);
    assert_eq!(joints.len(), paths(plays.world(), *other).len());
    let mut worst = 0.0f32;
    for (path, joint) in joints {
        let theirs = rig::joint(plays.world(), *other, &path);
        let (mine, clip) = (
            rig::drawn(falls.world(), joint),
            rig::drawn(plays.world(), theirs),
        );
        worst = worst
            .max(mine.translation.distance(clip.translation))
            .max(rig::turn_between(mine.rotation, clip.rotation));
    }
    assert!(
        worst < 1e-5,
        "4b: the next frame {worst} off the clip's pose"
    );
}

#[test]
fn acceptance_4c_its_owner_despawned_mid_fall_leaves_no_part_and_says_nothing() {
    fanalor_core::logging::init_captured();
    let mut app = rig::app();
    let owner = rig::character(&mut app, Transform3D::default(), IDLE);
    let mut session = Headless::new(app);
    session.step(5, STEP);
    rig::set_active(session.world_mut(), owner, true);
    session.step(20, STEP);
    assert_eq!(rig::parts(session.world(), owner).len(), 11);
    session.take_logs();
    despawn_recursive(session.world_mut(), owner);
    session.step(1, STEP);
    assert_eq!(
        session.world().component_count::<RagdollPart3D>(),
        0,
        "4c: no part the frame after"
    );
    session.step(30, STEP);
    let warned: Vec<String> = session
        .take_logs()
        .into_iter()
        .filter(|line| line.level <= log::Level::Warn)
        .map(|line| line.message)
        .collect();
    assert!(warned.is_empty(), "4d: {warned:#?}");
}

#[test]
fn acceptance_4e_a_hundred_switches_on_and_off_bring_the_entity_count_back() {
    let mut app = rig::app();
    let owner = rig::character(&mut app, Transform3D::default(), RUN);
    let mut session = Headless::new(app);
    session.step(3, STEP);
    let start = session.world().entity_count();
    for _ in 0..100 {
        rig::set_active(session.world_mut(), owner, true);
        session.step(2, STEP);
        assert_eq!(rig::parts(session.world(), owner).len(), 11);
        rig::set_active(session.world_mut(), owner, false);
        session.step(1, STEP);
    }
    assert_eq!(
        session.world().entity_count(),
        start,
        "4e: as many entities as before"
    );
}

#[test]
fn acceptance_4f_saved_mid_fall_the_scene_and_the_hierarchy_hold_no_part() {
    let mut app = rig::app();
    let owner = rig::character(&mut app, Transform3D::default(), IDLE);
    let mut session = Headless::new(app);
    rig::set_active(session.world_mut(), owner, true);
    session.step(20, STEP);
    let world = session.world();
    let parts: Vec<SceneId> = rig::parts(world, owner)
        .into_iter()
        .map(|(entity, _)| *world.get::<SceneId>(entity).expect("an identity"))
        .collect();
    assert_eq!(parts.len(), 11, "falling");
    let file = to_scene_file(world, session.registry()).expect("saved");
    let saved = file
        .entities
        .iter()
        .filter(|record| parts.contains(&record.id))
        .count();
    assert_eq!(saved, 0, "4f: the save holds no part");
    assert!(
        file.entities
            .iter()
            .all(|record| !record.components.contains_key(Joint3D::NAME)),
        "4g: nor a part's joint"
    );
    let listed = roots(world)
        .into_iter()
        .filter(|root| world.get::<RagdollPart3D>(*root).is_some())
        .count();
    assert_eq!(listed, 0, "4h: the hierarchy lists no part");
}

#[test]
fn a_joint_despawned_mid_fall_lets_every_part_go_and_the_rest_fall_again() {
    let mut app = rig::app();
    let owner = rig::character(&mut app, Transform3D::default(), IDLE);
    let mut session = Headless::new(app);
    session.step(5, STEP);
    rig::set_active(session.world_mut(), owner, true);
    session.step(20, STEP);
    assert_eq!(rig::parts(session.world(), owner).len(), 11);
    // The game cuts off the left forearm and takes its bone out of the
    // ragdoll in the same tick (one left in says why it cannot fall: the
    // scene's tests count that line; this one leaves the shared log quiet).
    let world = session.world_mut();
    const FOREARM: &str = "Import/Hips/Spine/UpperArmL/ForearmL";
    let forearm = rig::joint(world, owner, FOREARM);
    despawn_recursive(world, forearm);
    world
        .get_mut::<fanalor_scene::Ragdoll3D>(owner)
        .expect("a ragdoll")
        .bones
        .retain(|bone| bone.joint != FOREARM);
    session.step(1, STEP);
    let parts = rig::parts(session.world(), owner);
    assert_eq!(parts.len(), 10, "the rest, spawned again whole");
    assert!(parts
        .iter()
        .all(|(_, part)| session.world().is_alive(part.joint)));
    let joints = parts
        .iter()
        .filter(|(_, part)| part.joint == forearm)
        .count();
    assert_eq!(joints, 0, "no part drives the forearm");
}
