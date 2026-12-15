//! A clip's events fired as its player's clock passes them: once per
//! crossing at any frame rate, backwards in reverse, never while paused or
//! seeked; weighed by a crossfade at the event's moment, by a layer, and in
//! a synced blend only the heaviest clip's.

mod synced;

use fanalor_ecs::{Entity, World};

use super::*;
use crate::Transform2D;

/// A clip `length` seconds long, looping or not, holding the player still
/// and saying each of `events` (time, name).
fn clip(length: f32, looping: bool, events: &[(f32, &str)]) -> String {
    let events: Vec<String> = events
        .iter()
        .map(|(time, name)| format!("(time: {time:?}, name: \"{name}\")"))
        .collect();
    format!(
        "(looping: {looping}, length: {length:?}, tracks: [
            (property: Rotation, keys: [(time: 0.0, value: Float(0.0))]),
        ], events: [{}])",
        events.join(", ")
    )
}

fn store(files: &[(&str, String)]) -> AnimationClips {
    let root = fanalor_testkit::scratch_root().keep();
    for (name, text) in files {
        std::fs::write(root.join(name), text).expect("writes");
    }
    AnimationClips::new(root)
}

fn player(world: &mut World, clip: &str) -> Entity {
    let entity = world.spawn();
    world.insert(entity, Transform2D::default());
    world.insert(entity, AnimationPlayer::new(path(clip)));
    entity
}

fn playing(world: &mut World, entity: Entity) -> &mut AnimationPlayer {
    world.get_mut::<AnimationPlayer>(entity).expect("a player")
}

/// One frame of `delta`: the names fired, with their weights.
fn frame(world: &mut World, clips: &mut AnimationClips, delta: f32) -> Vec<(String, f32)> {
    let mut fired = FiredEvents::default();
    advance_firing(world, clips, delta, &mut fired);
    fired
        .events
        .into_iter()
        .map(|e| (e.name, e.weight))
        .collect()
}

fn names(fired: &[(String, f32)]) -> Vec<&str> {
    fired.iter().map(|(n, _)| n.as_str()).collect()
}

fn stepping() -> AnimationClips {
    store(&[(
        "step.anim.ron",
        clip(1.0, true, &[(0.25, "left"), (0.75, "right")]),
    )])
}

#[test]
fn ten_seconds_fire_twenty_events_each_in_the_frame_that_passes_it_at_any_rate() {
    for (frames, delta) in [(600, 1.0 / 60.0), (1440, 1.0 / 144.0), (300, 1.0 / 30.0)] {
        let mut clips = stepping();
        let mut world = World::new();
        player(&mut world, "step.anim.ron");
        let mut seen = Vec::new();
        for n in 1..=frames {
            for (name, weight) in frame(&mut world, &mut clips, delta) {
                assert_eq!(weight, 1.0, "a clip played alone");
                seen.push((n, name));
            }
        }
        assert_eq!(seen.len(), 20, "{frames} frames of {delta}");
        // The i-th event is at 0.25 + 0.5 i seconds: between the end of the
        // frame before the one that fired it and the end of that one.
        for (i, (n, name)) in seen.iter().enumerate() {
            let at = 0.25 + 0.5 * i as f32;
            let (start, end) = ((*n - 1) as f32 * delta, *n as f32 * delta);
            assert!(
                start - 1e-4 < at && at <= end + 1e-4,
                "{name} at {at}s fired in frame {n}: {start}..{end} ({delta})"
            );
            assert_eq!(name, if i % 2 == 0 { "left" } else { "right" });
        }
    }
}

#[test]
fn one_long_advance_fires_every_crossing_and_a_wrap_fires_the_start_once() {
    let mut clips = stepping();
    let mut world = World::new();
    player(&mut world, "step.anim.ron");
    let fired = frame(&mut world, &mut clips, 3.5);
    let all = names(&fired);
    assert_eq!(all.iter().filter(|n| **n == "left").count(), 4);
    assert_eq!(all.iter().filter(|n| **n == "right").count(), 3);
    assert_eq!(all[..3], ["left", "right", "left"], "in the order passed");

    let mut clips = store(&[("start.anim.ron", clip(1.0, true, &[(0.0, "start")]))]);
    let mut world = World::new();
    let entity = player(&mut world, "start.anim.ron");
    assert_eq!(
        names(&frame(&mut world, &mut clips, 0.05)),
        ["start"],
        "a clip started from 0 fires its events at 0"
    );
    assert!(frame(&mut world, &mut clips, 0.05).is_empty());
    playing(&mut world, entity).seek(0.95);
    assert_eq!(names(&frame(&mut world, &mut clips, 0.1)), ["start"]);
    assert!(frame(&mut world, &mut clips, 0.1).is_empty(), "once");
}

#[test]
fn backwards_fires_in_reverse_and_paused_or_seeked_fires_nothing() {
    let mut clips = stepping();
    let mut world = World::new();
    let entity = player(&mut world, "step.anim.ron");
    playing(&mut world, entity).seek(0.9);
    playing(&mut world, entity).speed = -1.0;
    assert_eq!(
        names(&frame(&mut world, &mut clips, 1.0)),
        ["right", "left"]
    );

    let mut world = World::new();
    let entity = player(&mut world, "step.anim.ron");
    playing(&mut world, entity).playing = false;
    for _ in 0..120 {
        assert!(
            frame(&mut world, &mut clips, 1.0 / 60.0).is_empty(),
            "paused"
        );
    }
    playing(&mut world, entity).playing = true;
    playing(&mut world, entity).seek(0.8);
    assert!(frame(&mut world, &mut clips, 0.0).is_empty(), "a seek");
    playing(&mut world, entity).seek(0.1);
    assert!(
        frame(&mut world, &mut clips, 0.1).is_empty(),
        "nothing between where it was put and where it went"
    );
    // A seek onto an event, or onto the start, fires it neither there nor
    // on the next move; a start from 0 does.
    let mut edges = store(&[(
        "edge.anim.ron",
        clip(1.0, true, &[(0.0, "start"), (0.25, "left")]),
    )]);
    let mut edge = World::new();
    let seeked = player(&mut edge, "edge.anim.ron");
    for time in [0.25, 0.0] {
        playing(&mut edge, seeked).seek(time);
        assert!(frame(&mut edge, &mut edges, 0.0).is_empty());
        assert!(
            frame(&mut edge, &mut edges, 0.1).is_empty(),
            "seeked to {time}"
        );
    }
    playing(&mut edge, seeked).restart();
    assert_eq!(names(&frame(&mut edge, &mut edges, 0.1)), ["start"]);
    // A scrub samples the clip without a player's clock.
    let handle = clips.load(&path("step.anim.ron"));
    for time in [0.25, 0.75, 0.0] {
        clips.get(handle).apply(&mut world, entity, time);
    }
    assert!(frame(&mut world, &mut clips, 0.0).is_empty());
}

#[test]
fn a_clip_that_does_not_loop_fires_through_its_end_once() {
    let mut clips = store(&[(
        "once.anim.ron",
        clip(1.0, false, &[(0.5, "middle"), (1.0, "end"), (2.0, "past")]),
    )]);
    let mut world = World::new();
    player(&mut world, "once.anim.ron");
    assert_eq!(
        names(&frame(&mut world, &mut clips, 5.0)),
        ["middle", "end", "past"],
        "one past the end fires at the end"
    );
    assert!(frame(&mut world, &mut clips, 5.0).is_empty(), "ended");
}

/// A 0.2 s crossfade from `fading`'s clip, half a second in, into a still
/// clip: the event at 0.6 s is half way through the fade.
fn fade_weights(delta: f32, min_weight: f32) -> Vec<(String, f32)> {
    let a = format!(
        "(looping: true, length: 1.0, tracks: [(property: Rotation, keys: [(time: 0.0, value: \
         Float(0.0))])], events: [(time: 0.6, name: \"swing\", min_weight: {min_weight:?})])"
    );
    let mut clips = store(&[("a.anim.ron", a), ("b.anim.ron", clip(1.0, true, &[]))]);
    let mut world = World::new();
    let entity = player(&mut world, "a.anim.ron");
    let mut fired = Vec::new();
    let mut elapsed = 0.0;
    while elapsed + delta <= 0.5 + 1e-4 {
        fired.extend(frame(&mut world, &mut clips, delta));
        elapsed += delta;
    }
    assert!(fired.is_empty(), "nothing before the fade");
    playing(&mut world, entity).cross_fade(path("b.anim.ron"), 0.2);
    for _ in 0..((0.3 / delta) as usize) {
        fired.extend(frame(&mut world, &mut clips, delta));
    }
    fired
}

#[test]
fn an_event_of_a_clip_faded_out_fires_at_its_weight_at_the_event_s_moment() {
    for delta in [1.0 / 60.0, 1.0 / 144.0] {
        let fired = fade_weights(delta, 0.0);
        assert_eq!(fired.len(), 1, "{fired:?}");
        let weight = fired[0].1;
        assert!((weight - 0.5).abs() < 1e-3, "{weight} at {delta}");
        assert!(fade_weights(delta, 0.6).is_empty(), "under its threshold");
    }
}

#[test]
fn a_synced_walk_and_run_fire_only_the_heavier_clip_s_footfalls() {
    let mut clips = store(&[
        (
            "walk.anim.ron",
            clip(1.0, true, &[(0.25, "walk"), (0.75, "walk")]),
        ),
        (
            "run.anim.ron",
            clip(0.6, true, &[(0.15, "run"), (0.45, "run")]),
        ),
    ]);
    let mut world = World::new();
    let entity = player(&mut world, "walk.anim.ron");
    playing(&mut world, entity).play_synced(SyncedClips::new([
        (path("walk.anim.ron"), 0.3),
        (path("run.anim.ron"), 0.7),
    ]));
    // The set loops every 0.3 × 1 + 0.7 × 0.6 = 0.72 s: ten cycles.
    let mut fired = Vec::new();
    for _ in 0..432 {
        fired.extend(frame(&mut world, &mut clips, 1.0 / 60.0));
    }
    assert_eq!(names(&fired), vec!["run"; 20], "two a cycle, Run's alone");
    assert!(fired.iter().all(|(_, w)| (w - 0.7).abs() < 1e-6));
}

#[test]
fn a_layer_s_events_fire_at_its_weight_and_its_player_s_entity() {
    let mut clips = stepping();
    let mut world = World::new();
    let entity = player(&mut world, "step.anim.ron");
    let mut layer = PlayerLayer::new(LayerBlend::Additive);
    layer.player.play(path("step.anim.ron"));
    layer.weight = 0.25;
    playing(&mut world, entity).layers_mut().push(layer);
    playing(&mut world, entity).playing = false;
    let mut fired = FiredEvents::default();
    advance_firing(&mut world, &mut clips, 0.5, &mut fired);
    let events: Vec<(Entity, &str, f32)> = fired
        .events
        .iter()
        .map(|e| (e.player, e.name.as_str(), e.weight))
        .collect();
    assert_eq!(events, [(entity, "left", 0.25)], "the motion is paused");
    assert_eq!(fired.events[0].clip.as_str(), "step.anim.ron");
}

#[test]
fn a_clip_file_round_trips_its_events_and_a_time_that_is_not_finite_is_dropped() {
    let mut original = AnimationClip {
        length: 1.0,
        looping: true,
        ..AnimationClip::default()
    };
    let mut event = ClipEvent::new(0.5, "footfall");
    event.arg = "left".to_owned();
    event.sound = Some(ClipSound {
        clip: Some(path("sounds/step.wav")),
        volume: 0.6,
        range: 15.0,
        bus: "sfx".to_owned(),
    });
    event.target = "Hips/ThighL/ShinL".to_owned();
    original.events.push(event);
    let clips = store(&[]);
    clips
        .write(&path("written.anim.ron"), &original)
        .expect("writes");
    let mut clips = AnimationClips::new(clips.root());
    let back = clips.load(&path("written.anim.ron"));
    assert_eq!(clips.get(back), &original);
    assert!(
        !ron::to_string(&AnimationClip::default())
            .expect("writes")
            .contains("events"),
        "none is not written"
    );

    let mut clips = store(&[(
        "nan.anim.ron",
        clip(1.0, true, &[(f32::NAN, "gone"), (0.5, "kept")]),
    )]);
    let handle = clips.load(&path("nan.anim.ron"));
    let kept: Vec<&str> = clips
        .get(handle)
        .events
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(kept, ["kept"]);
}

#[test]
fn a_sound_s_target_is_found_under_its_player() {
    use crate::hierarchy::{resolve_parents, set_parent};
    use crate::{Name, SceneId};
    let text = "(looping: true, length: 1.0, tracks: [(property: Rotation, keys: [(time: 0.0, \
                value: Float(0.0))])], events: [(time: 0.5, name: \"step\", sound: Some((clip: \
                Some(Path(\"step.wav\")))), target: \"leg/foot\"), (time: 0.6, name: \"lost\", \
                sound: Some(()), target: \"nowhere\")])";
    let mut clips = store(&[("walk.anim.ron", text.to_owned())]);
    let mut world = World::new();
    let entity = player(&mut world, "walk.anim.ron");
    world.insert(entity, SceneId::new());
    let mut parent = entity;
    let mut foot = entity;
    for name in ["leg", "foot"] {
        foot = world.spawn();
        world.insert(foot, SceneId::new());
        world.insert(foot, Name::new(name));
        world.insert(foot, Transform2D::default());
        set_parent(&mut world, foot, parent).expect("a plain reparent");
        parent = foot;
    }
    resolve_parents(&mut world);
    let mut fired = FiredEvents::default();
    advance_firing(&mut world, &mut clips, 0.7, &mut fired);
    let sounds: Vec<(Option<Entity>, &str)> = fired
        .sounds
        .iter()
        .map(|s| (s.at, s.target.as_str()))
        .collect();
    assert_eq!(sounds, [(Some(foot), "leg/foot"), (None, "nowhere")]);
    assert_eq!(fired.events.len(), 2);
}
