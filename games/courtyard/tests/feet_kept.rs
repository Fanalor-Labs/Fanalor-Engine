//! A player's feet left as the clip puts them where nothing under them is
//! ground, and its hips held steady along a kerb (stage 176,
//! `courtyard::feet`): the match run twice side by side, frame for frame —
//! as shipped, and with the legs' IK taken off, the clip's pose alone.
//! Walked into a crate, which it pushes, and into a wall, a toe the clip
//! pokes into either is not stood on top of it; walked along a 0.3 m
//! kerb's edge, one foot up on it, the other down beside it, the hips are
//! lowered for the lower foot and stay down through its swing.

use courtyard::feet::{FEET, HIPS, MAX_DROP};
use fanalor_core::Headless;
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::drawn_matrix_3d;
use fanalor_scene::{Collider3D, RigidBody3D, Transform3D, TwoBoneIk3D};

#[path = "support/session.rs"]
mod session;

/// The courtyard twice, the second's legs with no IK.
fn runs() -> [Headless; 2] {
    let mut runs = [
        session::open(session::app(), 320, 180),
        session::open(session::app(), 320, 180),
    ];
    for run in runs.iter_mut() {
        run.step(1, session::FRAME);
    }
    for foot in FEET {
        let tip = session::named(runs[1].world(), foot);
        runs[1].world_mut().remove::<TwoBoneIk3D>(tip);
    }
    runs
}

/// Where `name` is drawn.
fn drawn(session: &Headless, name: &str) -> Vec3 {
    let entity = session::named(session.world(), name);
    drawn_matrix_3d(session.world(), entity).translation.into()
}

/// Both players put at `at`, their capsules' centres.
fn put(runs: &mut [Headless; 2], at: Vec3) {
    for run in runs.iter_mut() {
        let player: Entity = session::named(run.world(), "Player");
        run.world_mut()
            .insert(player, Transform3D::from_translation(at));
    }
}

/// Both runs stepped a frame, walking forward (−Z) if `walking`.
fn step(runs: &mut [Headless; 2], walking: bool) {
    for run in runs.iter_mut() {
        if walking {
            assert!(run.press("move_forward"));
        } else {
            run.release("move_forward");
        }
        run.step(1, session::FRAME);
    }
}

/// How far the IK run's feet are from the clip's, the most of either.
fn feet_off(runs: &[Headless; 2]) -> f32 {
    FEET.iter()
        .map(|foot| (drawn(&runs[0], foot) - drawn(&runs[1], foot)).length())
        .fold(0.0, f32::max)
}

/// How far the IK run's feet are over the clip's, the most of either:
/// what standing on top of something would show.
fn feet_raised(runs: &[Headless; 2]) -> f32 {
    FEET.iter()
        .map(|foot| drawn(&runs[0], foot).y - drawn(&runs[1], foot).y)
        .fold(0.0, f32::max)
}

// A foot may be lowered a hair: a capsule pushing a crate rides up a few
// millimetres on it, and the feet are put on the floor below. Raised, it
// would be standing on what it pushes.
#[test]
fn a_crate_pushed_and_a_wall_walked_into_leave_the_feet_to_the_clip() {
    let mut runs = runs();
    // From the start, 4 m on to the first crate's face, and into it for
    // two seconds, pushing it.
    let crate_ = |run: &Headless| drawn(run, "Crate 1");
    let was = crate_(&runs[0]);
    let mut worst = 0.0_f32;
    let mut raised = 0.0_f32;
    for _ in 0..300 {
        step(&mut runs, true);
        worst = worst.max(feet_off(&runs));
        raised = raised.max(feet_raised(&runs));
    }
    let pushed = was.distance(crate_(&runs[0]));
    eprintln!(
        "crate: pushed {pushed} m; the feet at most {worst} m from the clip's, {raised} m over"
    );
    assert!(pushed > 0.2, "the crate was pushed {pushed} m");
    assert!(
        raised < 1e-3,
        "a foot was raised {raised} m over the clip's"
    );
    assert!(worst < 0.01, "a foot was {worst} m from the clip's");

    // Against the north wall, east of its doorway, walked into for two
    // seconds.
    put(&mut runs, Vec3::new(9.0, 0.9, -10.5));
    let (mut worst, mut raised) = (0.0_f32, 0.0_f32);
    for _ in 0..180 {
        step(&mut runs, true);
        worst = worst.max(feet_off(&runs));
        raised = raised.max(feet_raised(&runs));
    }
    let player = drawn(&runs[0], "Player");
    eprintln!("wall: at {player}; the feet at most {worst} m from the clip's, {raised} m over");
    assert!(player.z < -11.4, "the player stopped at {player}");
    assert!(
        raised < 1e-3,
        "a foot was raised {raised} m over the clip's"
    );
    assert!(worst < 0.01, "a foot was {worst} m from the clip's");
}

/// The kerb: a 0.3 m slab whose west edge runs along x = `EDGE`, from z
/// to z, west of the first crate and east of the fountain.
const EDGE: f32 = -2.0;
const KERB: [f32; 3] = [1.0, 0.3, 14.0];
const KERB_Z: f32 = 2.0;

#[test]
fn along_a_kerb_s_edge_the_hips_stay_down_through_the_lower_foot_s_swing() {
    let mut runs = runs();
    for run in runs.iter_mut() {
        let world = run.world_mut();
        let kerb = world.spawn();
        let half = Vec3::from(KERB) / 2.0;
        world.insert(
            kerb,
            Transform3D::from_translation(Vec3::new(EDGE + half.x, half.y, KERB_Z)),
        );
        world.insert(kerb, RigidBody3D::default());
        world.insert(kerb, Collider3D::cuboid(half));
    }
    // On the kerb, 5 cm in from its edge: the left foot (−X) is over the
    // floor, the right on the kerb.
    put(&mut runs, Vec3::new(EDGE + 0.05, 0.9 + KERB[1], 7.5));
    for _ in 0..30 {
        step(&mut runs, false);
    }
    // Walked along it for three seconds, the first one settling in.
    let mut lowered = Vec::new();
    for frame in 0..180 {
        step(&mut runs, true);
        let player = drawn(&runs[0], "Player");
        assert!(
            (player.x - EDGE - 0.05).abs() < 0.05 && player.y > 0.9 + KERB[1] - 0.05,
            "the player left the kerb's edge: {player}"
        );
        if frame >= 60 {
            lowered.push(drawn(&runs[1], HIPS).y - drawn(&runs[0], HIPS).y);
        }
    }
    let low = lowered.iter().copied().fold(f32::INFINITY, f32::min);
    let high = lowered.iter().copied().fold(0.0, f32::max);
    let walked = 7.5 - drawn(&runs[0], "Player").z;
    eprintln!("kerb: walked {walked} m, the hips lowered {low}..{high} m");
    assert!(walked > 3.0, "the player walked {walked} m");
    assert!(low > 0.2, "the hips rose to {low} m lowered");
    assert!(high <= MAX_DROP + 1e-4, "the hips were lowered {high} m");
    assert!(high - low < 0.03, "the hips bobbed {} m", high - low);
}
