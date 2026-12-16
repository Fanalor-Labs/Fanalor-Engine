//! Acceptance 5 and 7: while a ragdoll is on its owner's clips say
//! nothing and IK moves none of its joints; and it falls the same twice.

use std::cell::Cell;
use std::rc::Rc;

use fanalor_core::{Headless, Tick};
use fanalor_ecs::World;
use fanalor_render::glam::Vec3;
use fanalor_scene::keyframes::target::paths;
use fanalor_scene::{LookAt3D, RigidBody3D, Transform3D, TwoBoneIk3D};

use crate::rig::{self, IDLE, RUN, STEP};

#[test]
fn acceptance_5a_while_on_its_owners_clips_fire_no_events() {
    let said = Rc::new(Cell::new(0usize));
    let heard = Rc::clone(&said);
    let mut app = rig::app().with_update(move |tick: &mut Tick<'_>| {
        heard.set(heard.get() + tick.clip_events.len());
    });
    // The run says its footfalls.
    let owner = rig::character(&mut app, Transform3D::default(), RUN);
    let mut session = Headless::new(app);
    session.step(120, STEP);
    let running = said.replace(0);
    assert!(running > 0, "5a: the run says its steps: {running}");
    rig::set_active(session.world_mut(), owner, true);
    // The frame it is switched on hands the game what the clips said the
    // frame before, standing.
    session.step(1, STEP);
    said.set(0);
    session.step(120, STEP);
    assert_eq!(said.get(), 0, "5b: none while it lies there");
    rig::set_active(session.world_mut(), owner, false);
    session.step(120, STEP);
    assert!(said.get() > 0, "5c: back once it is off: {}", said.get());
}

/// Every drawn pose of `owner`'s joints, by path, bit for bit.
fn poses(world: &World, owner: fanalor_ecs::Entity) -> Vec<(String, [u32; 7])> {
    paths(world, owner)
        .into_iter()
        .map(|(path, joint)| {
            let t = rig::drawn(world, joint);
            let (p, q) = (t.translation, t.rotation);
            (path, [p.x, p.y, p.z, q.x, q.y, q.z, q.w].map(f32::to_bits))
        })
        .collect()
}

fn set_ik(world: &mut World, owner: fanalor_ecs::Entity, enabled: bool) {
    let foot = rig::joint(world, owner, "Import/Hips/ThighL/ShinL/FootL");
    world.get_mut::<TwoBoneIk3D>(foot).expect("a limb").enabled = enabled;
    let head = rig::joint(world, owner, "Import/Hips/Spine/Head");
    world.get_mut::<LookAt3D>(head).expect("a look").enabled = enabled;
}

#[test]
fn acceptance_5d_while_on_an_ik_on_a_ragdolled_joint_moves_nothing() {
    // The same fall twice in step; one has a leg reaching and a head
    // looking, switched on as it falls.
    let mut sessions = [true, false].map(|reaching| {
        let mut app = rig::app();
        let owner = rig::character(&mut app, Transform3D::default(), IDLE);
        let mut session = Headless::new(app);
        rig::reach_for_a_goal(session.world_mut(), owner);
        set_ik(session.world_mut(), owner, false);
        (session, owner, reaching)
    });
    for (session, owner, reaching) in &mut sessions {
        session.step(10, STEP);
        rig::set_active(session.world_mut(), *owner, true);
        set_ik(session.world_mut(), *owner, *reaching);
    }
    let mut frames = 0;
    for _ in 0..90 {
        for (session, ..) in &mut sessions {
            session.step(1, STEP);
        }
        let [(a, owner_a, _), (b, owner_b, _)] = &sessions;
        assert_eq!(
            poses(a.world(), *owner_a),
            poses(b.world(), *owner_b),
            "5d: the IK moved a joint"
        );
        frames += 1;
    }
    assert_eq!(frames, 90);
    // Switched off, the reaching one reaches again: the IK was live.
    let (session, owner, _) = &mut sessions[0];
    rig::set_active(session.world_mut(), *owner, false);
    session.step(2, STEP);
    let world = session.world();
    let foot = rig::joint(world, *owner, "Import/Hips/ThighL/ShinL/FootL");
    let goal = rig::joint(world, *owner, "Goal");
    let off = rig::drawn(world, foot)
        .translation
        .distance(rig::drawn(world, goal).translation);
    assert!(off < 1e-3, "5e: off, the foot reaches again: {off} m");
}

/// A small generator, so the seed is the test's own.
fn next(state: &mut u64) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 40) as f32 / (1u64 << 24) as f32
}

/// The courtyard character, standing for a seeded few frames, switched on
/// and shoved at the chest by a seeded push, then 300 steps: every part's
/// and joint's pose, bit for bit.
fn fall(seed: u64) -> Vec<[u32; 7]> {
    let mut state = seed;
    let mut app = rig::app();
    let owner = rig::character(&mut app, Transform3D::default(), RUN);
    let mut session = Headless::new(app);
    session.step(5 + (next(&mut state) * 30.0) as u32, STEP);
    rig::set_active(session.world_mut(), owner, true);
    session.step(1, STEP);
    let push = Vec3::new(next(&mut state) - 0.5, 0.0, next(&mut state) - 0.5) * 6.0;
    let world = session.world_mut();
    let chest = rig::parts(world, owner)
        .into_iter()
        .find(|(_, part)| {
            world
                .get::<fanalor_scene::Name>(part.joint)
                .is_some_and(|name| name.as_str() == "Spine")
        })
        .map(|(entity, _)| entity)
        .expect("a chest");
    world
        .get_mut::<RigidBody3D>(chest)
        .expect("a body")
        .velocity += push;
    session.step(300, STEP);
    let world = session.world();
    let mut parts = rig::parts(world, owner);
    parts.sort_by_key(|(_, part)| part.joint.index());
    let mut bits: Vec<[u32; 7]> = parts
        .into_iter()
        .map(|(entity, _)| {
            let t = world.get::<Transform3D>(entity).expect("placed");
            let (p, q) = (t.translation, t.rotation);
            [p.x, p.y, p.z, q.x, q.y, q.z, q.w].map(f32::to_bits)
        })
        .collect();
    bits.extend(poses(world, owner).into_iter().map(|(_, pose)| pose));
    bits
}

#[test]
fn acceptance_7_two_runs_from_one_seed_fall_bit_equal() {
    let first = fall(0x5EED_0177);
    assert_eq!(first.len(), 11 + 20, "11 parts and the model's 20 entities");
    assert_eq!(first, fall(0x5EED_0177), "7a: the same seed, the same fall");
    assert_ne!(first, fall(0x0BAD_5EED), "7b: another seed, another fall");
}
