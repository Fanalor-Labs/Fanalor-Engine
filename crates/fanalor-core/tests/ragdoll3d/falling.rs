//! Acceptance 1–3: falling — settled within its limits, every joint
//! drawn where its part is, and starting as fast as it ran.

use fanalor_core::Headless;
use std::cell::Cell;
use std::rc::Rc;

use fanalor_core::Tick;
use fanalor_render::glam::Vec3;
use fanalor_scene::{Joint3D, Name, RigidBody3D, Transform3D};

use crate::rig::{self, IDLE, RUN, STEP};

#[test]
fn acceptance_1_switched_on_standing_it_settles_on_the_floor_within_its_limits() {
    let mut app = rig::app();
    let owner = rig::character(&mut app, Transform3D::default(), IDLE);
    let mut session = Headless::new(app);
    session.step(10, STEP);
    rig::set_active(session.world_mut(), owner, true);
    // The worst over the whole fall, impacts included, not only at rest.
    let mut worst_limit = 0.0f32;
    let mut lowest = f32::MAX;
    for _ in 0..180 {
        session.step(1, STEP);
        let world = session.world();
        for (part, _) in rig::parts(world, owner) {
            lowest = lowest.min(rig::lowest(world, part));
            if world.get::<Joint3D>(part).is_some() {
                worst_limit = worst_limit.max(rig::past_limits(world, part));
            }
        }
    }
    let world = session.world();
    let parts = rig::parts(world, owner);
    assert_eq!(parts.len(), 11, "one part a bone");
    let mut fastest = 0.0f32;
    for (part, _) in &parts {
        let body = world.get::<RigidBody3D>(*part).expect("a body");
        fastest = fastest.max(body.velocity.length());
    }
    assert!(
        fastest < 0.1,
        "1a: still at 3 s, the fastest part at {fastest} m/s"
    );
    assert!(lowest >= -0.02, "1b: the lowest point reached {lowest} m");
    assert!(
        worst_limit <= 2.0,
        "1c: a joint stood {worst_limit}° past its limit"
    );
    // It fell: the hips' part is no longer standing at 0.95 m.
    let hips = rig::joint(world, owner, "Import/Hips");
    let hips_at = rig::drawn(world, hips).translation;
    assert!(hips_at.y < 0.5, "1d: the hips still at {hips_at}");
}

/// Not a multiple of the 60 Hz step, so most frames are drawn between two
/// ticks, the parts blended.
const FRAME: f32 = 1.0 / 50.0;

#[test]
fn acceptance_2_every_drawn_frame_each_driven_joint_is_where_its_part_is() {
    let mut app = rig::app();
    app.set_physics_interpolation(true);
    let owner = rig::character(&mut app, Transform3D::default(), IDLE);
    let mut session = Headless::new(app);
    // After the instance is brought in step with its model, which would
    // take these off as edits never recorded.
    rig::reach_for_a_goal(session.world_mut(), owner);
    session.step(10, FRAME);
    let world = session.world();
    let foot = rig::joint(world, owner, "Import/Hips/ThighL/ShinL/FootL");
    let goal = rig::joint(world, owner, "Goal");
    let reached = rig::drawn(world, foot)
        .translation
        .distance(rig::drawn(world, goal).translation);
    assert!(reached < 1e-3, "2a: the IK reaches before: {reached} m off");

    rig::set_active(session.world_mut(), owner, true);
    let (mut worst_place, mut worst_turn, mut between_ticks) = (0.0f32, 0.0f32, 0);
    for _ in 0..150 {
        session.step(1, FRAME);
        let world = session.world();
        let parts = rig::parts(world, owner);
        assert_eq!(parts.len(), 11);
        for (entity, part) in parts {
            let wanted = part.joint_pose(&rig::drawn(world, entity));
            let joint = rig::drawn(world, part.joint);
            worst_place = worst_place.max(joint.translation.distance(wanted.translation));
            worst_turn = worst_turn.max(rig::turn_between(joint.rotation, wanted.rotation));
            let tick = *world.get::<Transform3D>(entity).expect("placed");
            if tick
                .translation
                .distance(rig::drawn(world, entity).translation)
                > 1e-4
            {
                between_ticks += 1;
            }
        }
    }
    assert!(
        worst_place < 1e-4,
        "2b: a joint {worst_place} m from its part"
    );
    assert!(
        worst_turn < 1e-4,
        "2c: a joint {worst_turn} rad off its part"
    );
    assert!(
        between_ticks > 100,
        "2d: drawn between ticks {between_ticks} times"
    );
}

#[test]
fn acceptance_3_switched_on_while_running_the_hips_start_running() {
    const SPEED: f32 = 5.0;
    let first = Rc::new(Cell::new(None::<Vec3>));
    let seen = Rc::clone(&first);
    let mut app = rig::app().with_fixed_update(move |tick: &mut Tick<'_>| {
        if seen.get().is_some() {
            return;
        }
        let hips = tick
            .world
            .query::<fanalor_scene::RagdollPart3D>()
            .find(|(_, part)| {
                tick.world
                    .get::<Name>(part.joint)
                    .is_some_and(|name| name.as_str() == "Hips")
            })
            .map(|(entity, _)| entity);
        if let Some(hips) = hips {
            let body = tick.world.get::<RigidBody3D>(hips).expect("a body");
            seen.set(Some(body.velocity));
        }
    });
    let owner = rig::character(&mut app, Transform3D::default(), RUN);
    let mut session = Headless::new(app.with_update(move |tick: &mut Tick<'_>| {
        let delta = tick.delta;
        let root = tick.world.get_mut::<Transform3D>(owner).expect("placed");
        root.translation.z += SPEED * delta;
    }));
    session.step(30, STEP);
    rig::set_active(session.world_mut(), owner, true);
    session.step(1, STEP);
    let start = first.get().expect("3a: the hips' part ticked");
    // Forward (+Z, the character's front) as the root ran; up and down as
    // the run's own bob moved the hips, which is the clip's, not lost.
    assert!(
        (start.z - SPEED).abs() < 0.25,
        "3b: the hips start at {start} m/s, not {SPEED} forward"
    );
    assert!(start.x.abs() < 0.25, "3c: the hips start sideways: {start}");
}
