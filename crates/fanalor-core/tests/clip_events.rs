//! A clip's events as a game is handed them: run headless, each event in
//! exactly one per-frame tick — the frame after its clip crossed it —
//! never in the fixed one, none while the simulation is off; a sound
//! event played at its target the frame it crosses, placed there for a
//! listener; and a clip file with
//! an event at a time that is not finite read with one warning, a missing
//! sound target said once.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver};

use fanalor_assets::AssetPath;
use fanalor_audio::{Audio, Command};
use fanalor_core::{App, Headless};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::{resolve_parents, set_parent};
use fanalor_scene::{AnimationPlayer, AudioListener, Name, SceneId, Transform3D};
use fanalor_testkit::scratch_root;

const FRAME: f32 = 1.0 / 60.0;

/// A 1 s looping clip saying `left` at 0.25 s and `right` at 0.75 s, the
/// right one with a sound at `Leg/Foot`.
const STEP: &str = r#"(
    looping: true,
    length: 1.0,
    tracks: [(property: Rotation3D, keys: [(time: 0.0, value: Quat((0.0, 0.0, 0.0, 1.0)))])],
    events: [
        (time: 0.25, name: "left", arg: "L"),
        (time: 0.75, name: "right", arg: "R",
         sound: Some((clip: Some(Path("thud.wav")), volume: 0.5, range: 0.0)),
         target: "Leg/Foot"),
    ],
)"#;

/// A root playing `step.anim.ron` (`STEP`, or `text`) with `Leg/Foot`
/// under it — the leg 5 m to the right of a listener at the root's place,
/// facing −Z — in an app
/// whose per-frame and fixed ticks record the events they are handed, by
/// frame, into the two lists.
struct Rig {
    session: Headless,
    player: Entity,
    per_frame: Rc<RefCell<Vec<(u32, String, String)>>>,
    fixed: Rc<RefCell<usize>>,
    commands: Receiver<Command>,
}

fn rig() -> Rig {
    rig_of(STEP)
}

fn rig_of(text: &str) -> Rig {
    let root = scratch_root().keep();
    std::fs::write(root.join("step.anim.ron"), text).expect("written");
    let thud: Vec<f64> = (0..2205).map(|i| ((i % 50) as f64 / 50.0) - 0.5).collect();
    std::fs::write(
        root.join("thud.wav"),
        fanalor_testkit::synth::wav_mono16(&thud, 22050),
    )
    .expect("written");
    let per_frame = Rc::new(RefCell::new(Vec::new()));
    let fixed = Rc::new(RefCell::new(0));
    let (seen, fixed_seen) = (Rc::clone(&per_frame), Rc::clone(&fixed));
    let mut frame = 0;
    let (sender, commands) = channel();
    let mut app = App::default()
        .with_asset_root(root)
        .with_audio(Audio::feeding(sender))
        .with_update(move |tick| {
            frame += 1;
            for event in tick.clip_events {
                seen.borrow_mut()
                    .push((frame, event.name.clone(), event.arg.clone()));
            }
        })
        .with_fixed_update(move |tick| *fixed_seen.borrow_mut() += tick.clip_events.len());
    let world = &mut app.world;
    let player = world.spawn();
    world.insert(player, SceneId::new());
    world.insert(player, Transform3D::default());
    let clip = AssetPath::new("step.anim.ron").expect("valid");
    world.insert(player, AnimationPlayer::new(clip));
    let ears = world.spawn();
    world.insert(ears, Transform3D::default());
    world.insert(ears, AudioListener::default());
    let mut parent = player;
    for (name, at) in [("Leg", Vec3::X * 5.0), ("Foot", Vec3::ZERO)] {
        let child = world.spawn();
        world.insert(child, SceneId::new());
        world.insert(child, Name::new(name));
        world.insert(child, Transform3D::from_translation(at));
        set_parent(world, child, parent).expect("a plain reparent");
        parent = child;
    }
    resolve_parents(world);
    Rig {
        session: Headless::new(app),
        player,
        per_frame,
        fixed,
        commands,
    }
}

/// The volume of each play of the 0.1 s thud sent since last asked.
fn thuds(commands: &Receiver<Command>) -> Vec<f32> {
    placed(commands)
        .into_iter()
        .map(|(volume, _)| volume)
        .collect()
}

/// The volume and pan of each play of the thud sent since last asked.
fn placed(commands: &Receiver<Command>) -> Vec<(f32, f32)> {
    commands
        .try_iter()
        .filter_map(|command| match command {
            Command::Play { clip, params, .. } if clip.frames() == 2205 => {
                Some((params.volume, params.pan))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn each_event_reaches_exactly_one_tick_the_frame_after_its_crossing() {
    let mut rig = rig();
    // Ten seconds at 60 frames a second: 20 events, each in one tick.
    rig.session.step(600, FRAME);
    let seen = rig.per_frame.borrow().clone();
    assert_eq!(seen.len(), 20, "{seen:?}");
    for (i, (frame, name, arg)) in seen.iter().enumerate() {
        // Crossed in frame 15 + 30 i (0.25 s + 0.5 s i), read in the next.
        let crossed = 15 + 30 * i as u32;
        assert!(
            (crossed..=crossed + 2).contains(frame),
            "{name} {i} read in frame {frame}"
        );
        let (want, want_arg) = if i % 2 == 0 {
            ("left", "L")
        } else {
            ("right", "R")
        };
        assert_eq!((name.as_str(), arg.as_str()), (want, want_arg));
    }
    assert_eq!(*rig.fixed.borrow(), 0, "the fixed hook is handed none");
    assert!(
        rig.session.clip_events().is_empty(),
        "handed out, then gone"
    );

    // Off: no tick, no clip, and what the last frame fired is not kept
    // for the tick after the simulation is back.
    for _ in 0..30 {
        rig.session.step(1, FRAME);
        if !rig.session.clip_events().is_empty() {
            break;
        }
    }
    assert_eq!(rig.session.clip_events().len(), 1, "fired, not yet read");
    rig.session.set_simulating(false);
    rig.session.step(120, FRAME);
    rig.session.set_simulating(true);
    rig.session.step(1, FRAME);
    assert_eq!(rig.per_frame.borrow().len(), 20, "none while off");
}

#[test]
fn a_sound_event_plays_at_its_target_the_frame_it_crosses() {
    let mut rig = rig();
    rig.session.step(44, FRAME);
    assert!(thuds(&rig.commands).is_empty(), "before 0.75 s");
    rig.session.step(2, FRAME);
    assert_eq!(thuds(&rig.commands), [0.5], "range 0: not positional");
    assert!(rig
        .session
        .world()
        .get::<AnimationPlayer>(rig.player)
        .is_some());
    rig.session.step(60, FRAME);
    assert_eq!(thuds(&rig.commands).len(), 1, "once a loop");
}

#[test]
fn a_positional_sound_event_is_heard_from_its_target_not_its_player() {
    let mut rig = rig_of(&STEP.replace("range: 0.0", "range: 10.0"));
    rig.session.step(46, FRAME);
    let heard = placed(&rig.commands);
    assert_eq!(heard.len(), 1, "{heard:?}");
    let (volume, pan) = heard[0];
    // 5 m out of 10: a quarter of 0.5; hard right of a listener facing −Z.
    assert!((volume - 0.125).abs() < 1e-3, "{volume}");
    assert!(pan > 0.9, "{pan}");

    // The same event with no such target plays at the player: 0 m away.
    let mut rig = rig_of(
        &STEP
            .replace("range: 0.0", "range: 10.0")
            .replace("Leg/Foot", "Arm"),
    );
    rig.session.step(46, FRAME);
    assert_eq!(placed(&rig.commands), [(0.5, 0.0)]);
}

#[test]
fn a_clip_with_an_event_at_no_finite_time_is_read_with_one_warning() {
    fanalor_core::logging::init(false);
    let root = scratch_root();
    let text = STEP.replace("time: 0.25", "time: NaN");
    std::fs::write(root.join("nan.anim.ron"), text).expect("written");
    let mut app = App::default().with_asset_root(root.to_path_buf());
    let player = app.world.spawn();
    app.world.insert(player, Transform3D::default());
    let clip = AssetPath::new("nan.anim.ron").expect("valid");
    app.world.insert(player, AnimationPlayer::new(clip));
    let mut session = Headless::new(app);
    session.take_logs();
    session.step(120, FRAME);
    let said: Vec<String> = session
        .take_logs()
        .into_iter()
        .filter(|l| l.level == log::Level::Warn && l.message.contains("nan.anim.ron"))
        .map(|l| l.message)
        .collect();
    let dropped = said.iter().filter(|m| m.contains("not finite")).count();
    assert_eq!(dropped, 1, "{said:?}");
    assert!(
        said.iter().any(|m| m.contains("dropped 1 event")),
        "{said:?}"
    );
    // Its sound's target is not there (this player has no `Leg`): said once
    // over two loops, the sound played at the player.
    let missing = said.iter().filter(|m| m.contains("`Leg/Foot`")).count();
    assert_eq!(missing, 1, "{said:?}");
}
