//! A player's feet on the ground (stage 176, `courtyard::feet`): the same
//! match run twice side by side, frame for frame — as shipped, and with
//! the legs' IK taken off, which is the clip's pose alone. On the flat the
//! feet are where the clip puts them; standing across the tower's first
//! flight, a 34° ramp, both soles are on it and the hips are lowered no
//! more than `MAX_DROP`.

use courtyard::feet::{FEET, HIPS, MAX_DROP};
use fanalor_core::Headless;
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::drawn_matrix_3d;
use fanalor_scene::{Transform3D, TwoBoneIk3D};

#[path = "support/session.rs"]
mod session;

/// The first flight's top, as the generator lays it (`tests/assets/
/// tower.rs`): from (x, y) to (x, y) across the near lane's z.
const FROM: [f32; 2] = [-4.5, 0.0];
const TO: [f32; 2] = [-10.5, 4.05];
const LANE: [f32; 2] = [-16.5, -15.0];

/// Where `name` is drawn.
fn drawn(session: &Headless, name: &str) -> Vec3 {
    let entity = session::named(session.world(), name);
    drawn_matrix_3d(session.world(), entity).translation.into()
}

/// How far `at` is above the flight's top, at right angles to it.
fn above_flight(at: Vec3) -> f32 {
    let slope = (TO[1] - FROM[1]) / (TO[0] - FROM[0]);
    let top = FROM[1] + (at.x - FROM[0]) * slope;
    (at.y - top) * slope.atan().cos()
}

/// Both runs stepped `frames` frames.
fn step(runs: &mut [Headless; 2], frames: u32) {
    for run in runs.iter_mut() {
        run.step(frames, session::FRAME);
    }
}

/// Both players put at `at`, their capsules' centres.
fn put(runs: &mut [Headless; 2], at: Vec3) {
    for run in runs.iter_mut() {
        let player: Entity = session::named(run.world(), "Player");
        run.world_mut()
            .insert(player, Transform3D::from_translation(at));
    }
}

#[test]
fn feet_stand_on_a_34_degree_flight_and_as_the_clip_puts_them_on_the_flat() {
    let mut runs = [
        session::open(session::app(), 320, 180),
        session::open(session::app(), 320, 180),
    ];
    step(&mut runs, 1);
    // The second run's legs have no IK: the clip's pose alone.
    for foot in FEET {
        let tip = session::named(runs[1].world(), foot);
        runs[1].world_mut().remove::<TwoBoneIk3D>(tip);
    }

    // On the flat, standing where it spawned.
    step(&mut runs, 120);
    // The knees too: a foot left where it was could still have its leg
    // bent another way.
    for name in FEET.into_iter().chain(["ShinL", "ShinR", HIPS]) {
        let (ik, clip) = (drawn(&runs[0], name), drawn(&runs[1], name));
        let off = (ik - clip).length();
        eprintln!("flat: {name} at {ik}, the clip's {clip}, {off} m off");
        assert!(off < 1e-3, "on the flat {name} is {off} m from the clip's");
    }

    // Across the first flight, halfway up, facing −Z: the left foot
    // (−X) is the higher.
    let lane = (LANE[0] + LANE[1]) / 2.0;
    put(&mut runs, Vec3::new(-7.5, 3.4, lane));
    step(&mut runs, 120);
    let slope = ((TO[1] - FROM[1]) / (FROM[0] - TO[0])).atan().to_degrees();
    assert!((slope - 34.0).abs() < 0.1, "the flight is {slope}°");
    let mut clip_most = 0.0_f32;
    for foot in FEET {
        let ik = above_flight(drawn(&runs[0], foot));
        let clip = above_flight(drawn(&runs[1], foot));
        clip_most = clip_most.max(clip);
        eprintln!("flight: {foot} {ik} m above it, {clip} m by the clip alone");
        assert!(ik.abs() < 0.03, "{foot} is {ik} m off the flight");
    }
    // The clip alone leaves a foot well clear of it: the IK did this.
    assert!(
        clip_most > 0.08,
        "the clip's lower foot is {clip_most} m up"
    );
    let lowered = drawn(&runs[1], HIPS).y - drawn(&runs[0], HIPS).y;
    eprintln!("flight: the hips lowered {lowered} m");
    assert!(lowered > 0.05, "the hips were lowered {lowered} m");
    assert!(
        lowered <= MAX_DROP + 1e-4,
        "the hips were lowered {lowered} m"
    );
}
