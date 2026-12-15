//! Clip events (stage 175): a crowd's clocks crossing four events a clip,
//! beside the same crowd with none — both in one run, so their ratio is
//! the price of firing.

use fanalor_assets::{ClipEvent, ClipSound};
use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_scene::hierarchy::{resolve_parents, set_parent};
use fanalor_scene::keyframes::{self, FiredEvents, Property, Track, Value};
use fanalor_scene::{AnimationClip, AnimationClips, AnimationPlayer, Name, SceneId, Transform2D};
use fanalor_testkit::Scratch;

use super::{path, unwritable, FRAME};
use crate::harness::{iter, measure};
use crate::suite::Bench;

/// Players advanced per frame: a large crowd, so firing is most of what
/// differs between the two.
const PLAYERS: usize = 1000;

/// The clip every player plays.
const CLIP: &str = "walk.anim.ron";

/// The child each player's clip moves, and its sounds are played at.
const FOOT: &str = "foot";

pub(super) fn benches() -> Vec<Bench> {
    [4, 0]
        .into_iter()
        .map(|events| {
            Bench::new(format!("keyframes/events-{events}"), 30.0, move |config| {
                let Some((_root, mut world, mut clips)) = crowd(events) else {
                    return unwritable();
                };
                let mut fired = FiredEvents::default();
                measure(
                    config,
                    1,
                    iter(|| {
                        // What a frame hands to the next tick, then drops.
                        fired.clear();
                        keyframes::advance_firing(&mut world, &mut clips, FRAME, &mut fired);
                    }),
                )
                .into()
            })
        })
        .collect()
}

/// A looping second moving the foot, with `events` evenly spaced footfalls,
/// each a sound at the foot — the common case, and the dearest.
fn clip(events: usize) -> AnimationClip {
    let mut track = Track::new(FOOT, Property::Translation2D);
    for k in 0..4 {
        let at = k as f32 / 3.0;
        track.set_key(at, Value::Vec2(Vec2::new(at, -at)));
    }
    let mut clip = AnimationClip {
        length: 1.0,
        looping: true,
        tracks: vec![track],
        ..AnimationClip::default()
    };
    clip.events = (0..events)
        .map(|n| {
            let mut event = ClipEvent::new((n as f32 + 0.5) / events as f32, "footfall");
            event.arg = if n % 2 == 0 { "left" } else { "right" }.to_owned();
            event.target = FOOT.to_owned();
            event.sound = Some(ClipSound {
                clip: Some(path("footstep.wav")),
                ..ClipSound::default()
            });
            event
        })
        .collect();
    clip
}

/// [`PLAYERS`] players, each with a foot, playing [`clip`] — each started
/// at its own moment, so every frame some cross an event; the store
/// written to a scratch root (removed when the answer's first element
/// drops).
fn crowd(events: usize) -> Option<(Scratch, World, AnimationClips)> {
    let root = fanalor_testkit::scratch_root();
    let clips = AnimationClips::new(&root);
    clips.write(&path(CLIP), &clip(events)).ok()?;
    let mut world = World::new();
    for n in 0..PLAYERS {
        let player = world.spawn();
        world.insert(player, SceneId::new());
        world.insert(player, Transform2D::default());
        let mut playing = AnimationPlayer::new(path(CLIP));
        playing.seek(n as f32 / PLAYERS as f32);
        world.insert(player, playing);
        let foot = world.spawn();
        world.insert(foot, SceneId::new());
        world.insert(foot, Name::new(FOOT));
        world.insert(foot, Transform2D::default());
        set_parent(&mut world, foot, player).ok()?;
    }
    resolve_parents(&mut world);
    Some((root, world, clips))
}
