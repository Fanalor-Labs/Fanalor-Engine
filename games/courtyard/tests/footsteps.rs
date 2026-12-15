//! The game's footsteps as the mixer is told them: the courtyard played
//! headless into an `Audio` whose commands come back here, the player
//! walked forward for ten seconds, then run for ten, and each footstep a
//! play of `sounds/footstep.wav` — fired by the `Walk` and `Run` clips'
//! footfall events (`models/character.gltf.import.ron`), once, at its
//! volume or less over its range — at the cadence the gait is drawn at,
//! each while its foot is planted, heard from that foot. Standing, none.
//! (`footsteps_speeds.rs` has the speeds in between, and a fall.)

use fanalor_assets::{AssetPath, ModelImport};

#[path = "support/session.rs"]
mod session;

#[path = "support/footsteps.rs"]
mod footsteps;

use footsteps::{heard_in, Frame, Yard};

/// What the stride arithmetic counted before the clips said when a foot
/// steps, in this test's ten seconds from a standing start: walking (two a
/// second) and running (3⅓). Measured on the branch's base (`ef29d2a`,
/// `games/courtyard/src/footsteps.rs`) by this same scenario — a second
/// standing, ten walking, two stopping, ten running — counting the
/// footstep plays the mixer was sent in each ten seconds.
const TODAY: [usize; 2] = [19, 32];

/// How far above the lowest its foot reaches in the gait a footfall's
/// foot may be, metres: planted, give or take the heel's roll.
const PLANTED: f32 = 0.03;

/// The steady footfalls of `frames` (after the first second, while the
/// player speeds up and the blend moves) whose foot was not planted then:
/// not the lower foot, or more than [`PLANTED`] over its lowest.
fn unplanted(frames: &[Frame]) -> (usize, Vec<String>) {
    let lowest = |foot: usize| {
        frames
            .iter()
            .map(|f| f.soles[foot])
            .fold(f32::INFINITY, f32::min)
    };
    let floors = [lowest(0), lowest(1)];
    let mut steady = 0;
    let mut off = Vec::new();
    for (n, frame) in frames.iter().enumerate().skip(60) {
        for &foot in &frame.footfalls {
            steady += 1;
            let planted = |f: &Frame| {
                f.soles[foot] < f.soles[1 - foot] && f.soles[foot] - floors[foot] < PLANTED
            };
            let near = &frames[n.saturating_sub(1)..(n + 2).min(frames.len())];
            if !near.iter().any(planted) {
                off.push(format!("foot {foot} in frame {n}: {:?}", frame.soles));
            }
        }
    }
    (steady, off)
}

#[test]
fn walking_and_running_step_at_their_cadence_each_foot_planted_and_standing_none() {
    fanalor_core::logging::init(false);
    let mut yard = Yard::open();
    yard.session.take_logs();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let model = AssetPath::new("models/character.gltf").expect("valid");
    let import = ModelImport::read(&root, &model).expect("the character's settings");
    let loudest = import.events["Walk"][0]
        .sound
        .as_ref()
        .expect("a footfall's sound")
        .volume;

    // Standing a second: no footsteps.
    assert!(heard_in(&yard.frames(60)).is_empty());

    assert!(yard.session.press("move_forward"));
    let walked = yard.frames(600);
    yard.session.release("move_forward");
    yard.frames(120);
    assert!(yard.session.press("run") && yard.session.press("move_forward"));
    let ran = yard.frames(600);
    let (walk_steady, walk_off) = unplanted(&walked);
    let (run_steady, run_off) = unplanted(&ran);
    let [walk_heard, run_heard] = [heard_in(&walked).len(), heard_in(&ran).len()];
    eprintln!(
        "{walk_heard} footsteps walking ({walk_steady} steady, off: {walk_off:?}); \
         {run_heard} running ({run_steady} steady, off: {run_off:?})"
    );
    let [walking, running] = TODAY;
    assert!(
        walk_heard.abs_diff(walking) <= 1,
        "walking: {walk_heard} against {walking}"
    );
    assert!(
        run_heard.abs_diff(running) <= 1,
        "running: {run_heard} against {running}"
    );
    for (volume, looping) in walked.iter().chain(&ran).flat_map(|f| &f.steps) {
        assert!(!looping, "a footstep plays once");
        assert!(
            *volume > 0.0 && *volume <= loudest + 1e-6,
            "heard from the foot, no louder than its sound: {volume}"
        );
    }
    // Nine seconds of each gait at two a cycle.
    assert!(walk_steady >= 17, "{walk_steady}");
    assert!(run_steady >= 29, "{run_steady}");
    assert!(walk_off.is_empty(), "walking: {walk_off:?}");
    assert!(run_off.is_empty(), "running: {run_off:?}");
    // Each sound found its shin under the player: none played at the
    // player for want of it.
    let unplaced: Vec<String> = yard
        .session
        .take_logs()
        .into_iter()
        .map(|line| line.message)
        .filter(|message| message.contains("under the player"))
        .collect();
    assert!(unplaced.is_empty(), "{unplaced:?}");
}
