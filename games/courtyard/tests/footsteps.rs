//! The game's footsteps as the mixer is told them: the courtyard played
//! headless into an `Audio` whose commands come back here, the player
//! walked forward for ten seconds, then run for ten, and each footstep a
//! play of `sounds/footstep.wav` — fired by the `Walk` and `Run` clips'
//! footfall events (`models/character.gltf.import.ron`), once, at its
//! volume or less over its range — at the cadence the gait is drawn at,
//! each in the frame its foot is at its lowest. Standing, none.

use std::path::Path;
use std::sync::mpsc::{channel, Receiver};

use fanalor_assets::{AssetPath, ModelImport};
use fanalor_audio::{Audio, Command};
use fanalor_core::Headless;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::world_matrix_3d;

#[path = "support/session.rs"]
mod session;

/// What the stride arithmetic counted before the clips said when a foot
/// comes down, in this test's ten seconds from a standing start: walking
/// (two a second) and running (3⅓).
const TODAY: [usize; 2] = [19, 32];

/// The footsteps among `commands`: plays of a clip `frames` long, as
/// `(volume, looping)`.
fn steps(commands: &Receiver<Command>, frames: usize) -> Vec<(f32, bool)> {
    commands
        .try_iter()
        .filter_map(|command| match command {
            Command::Play { clip, params, .. } if clip.frames() == frames => {
                Some((params.volume, params.looping))
            }
            _ => None,
        })
        .collect()
}

fn footstep_frames() -> usize {
    fanalor_audio::decode(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sounds/footstep.wav"))
        .expect("the footstep decodes")
        .frames()
}

/// How high the sole under `shin` is in the world: the lowest corner of
/// its foot block, given in the shin's own space (the generator's block,
/// `tests/assets/character.rs`, less the shin's bind place: `side` is +1
/// for the left, which is at +X, −1 for the right).
fn sole(world: &World, shin: Entity, side: f32) -> f32 {
    let at = world_matrix_3d(world, shin);
    let mut lowest = f32::INFINITY;
    for x in [0.02, 0.16] {
        for y in [0.0, 0.07] {
            for z in [-0.08, 0.15] {
                let corner = Vec3::new(side * (x - 0.09), y - 0.48, z);
                lowest = lowest.min(at.transform_point3(corner).y);
            }
        }
    }
    lowest
}

/// One gait's frames: the footsteps heard, how many footfalls fired in its
/// steady part (after its first second, while the player speeds up and
/// the blend moves), and those more than a frame from their foot's
/// lowest point.
struct Gait {
    steps: Vec<(f32, bool)>,
    footfalls: usize,
    off: Vec<String>,
}

fn gait(
    session: &mut Headless,
    commands: &Receiver<Command>,
    frames: usize,
    shins: [Entity; 2],
) -> Gait {
    let clip_frames = footstep_frames();
    let mut heard = Vec::new();
    let mut soles: [Vec<f32>; 2] = [Vec::new(), Vec::new()];
    let mut fired = Vec::new();
    for frame in 0..frames {
        session.step(1, session::FRAME);
        heard.extend(steps(commands, clip_frames));
        for (foot, side) in [(0, 1.0), (1, -1.0)] {
            soles[foot].push(sole(session.world(), shins[foot], side));
        }
        // What this frame's clips fired: the next tick's.
        for event in session.clip_events() {
            if event.name == "footfall" {
                fired.push((frame, usize::from(event.arg == "right")));
            }
        }
    }
    let lowest = |foot: usize, frame: usize| {
        let s = &soles[foot];
        frame > 0 && frame + 1 < s.len() && s[frame] <= s[frame - 1] && s[frame] <= s[frame + 1]
    };
    let steady: Vec<(usize, usize)> = fired.into_iter().filter(|(f, _)| *f >= 60).collect();
    let off = steady
        .iter()
        .filter(|&&(frame, foot)| !(frame - 1..=frame + 1).any(|f| lowest(foot, f)))
        .map(|(frame, foot)| format!("foot {foot} in frame {frame}"))
        .collect();
    Gait {
        steps: heard,
        footfalls: steady.len(),
        off,
    }
}

#[test]
fn walking_and_running_step_at_their_cadence_each_foot_at_its_lowest_and_standing_none() {
    let (sender, commands) = channel();
    let app = session::app().with_audio(Audio::feeding(sender));
    let mut session = session::open(app, 640, 360);
    // The game spawns its player on its first turn.
    session.step(1, session::FRAME);
    let shins = [
        session::named(session.world(), "ShinL"),
        session::named(session.world(), "ShinR"),
    ];
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let model = AssetPath::new("models/character.gltf").expect("valid");
    let import = ModelImport::read(&root, &model).expect("the character's settings");
    let loudest = import.events["Walk"][0]
        .sound
        .as_ref()
        .expect("a footfall's sound")
        .volume;

    // Standing a second: no footsteps.
    session.step(60, session::FRAME);
    assert_eq!(steps(&commands, footstep_frames()), vec![]);

    assert!(session.press("move_forward"));
    let walked = gait(&mut session, &commands, 600, shins);
    session.release("move_forward");
    session.step(120, session::FRAME);
    steps(&commands, footstep_frames());
    assert!(session.press("run") && session.press("move_forward"));
    let ran = gait(&mut session, &commands, 600, shins);
    eprintln!(
        "{} footsteps walking ({} steady, off: {:?}); {} running ({} steady, off: {:?})",
        walked.steps.len(),
        walked.footfalls,
        walked.off,
        ran.steps.len(),
        ran.footfalls,
        ran.off,
    );
    let [walking, running] = TODAY;
    assert!(
        walked.steps.len().abs_diff(walking) <= 1,
        "walking: {} against {walking}",
        walked.steps.len()
    );
    assert!(
        ran.steps.len().abs_diff(running) <= 1,
        "running: {} against {running}",
        ran.steps.len()
    );
    for (volume, looping) in walked.steps.iter().chain(&ran.steps) {
        assert!(!looping, "a footstep plays once");
        assert!(
            *volume > 0.0 && *volume <= loudest + 1e-6,
            "heard from the foot, no louder than its sound: {volume}"
        );
    }
    // Nine seconds of each gait at two a cycle.
    assert!(walked.footfalls >= 17, "{}", walked.footfalls);
    assert!(ran.footfalls >= 29, "{}", ran.footfalls);
    assert!(walked.off.is_empty(), "walking: {:?}", walked.off);
    assert!(ran.off.is_empty(), "running: {:?}", ran.off);
}
