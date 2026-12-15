//! A frame of every player: clocks run, poses sampled, mixed and written,
//! and the events the clocks crossed handed out.

use std::ops::Range;

use fanalor_ecs::{Entity, World};

use super::fired::FiredEvents;
use super::firing::{hand_out, Crossing};
use super::frame::{step, Frame};
use super::layered;
use super::player::AnimationPlayer;
use super::report::report;
use super::sample::{keep, sample_frame, Buffers};
use super::store::AnimationClips;
use super::synced::Pick;
use super::target::Children;

/// Runs every playing [`AnimationPlayer`] `delta` seconds and writes its
/// clip's values — or its synced clips' mix, or, while it fades, the mix of
/// what it plays and what it fades out — each property once, its layers
/// composited over it.
///
/// Per frame, as `SpriteAnimation` is: what is animated is what is drawn.
/// A player applies nothing while it is not playing, so an entity whose clip
/// has ended — or was paused — can be moved by other code without the clip
/// putting it back. A dynamic body's transform is the simulation's: the
/// step after this overwrites it, so animate a kinematic body, or a child.
///
/// A frame samples into a few buffers reused across every player, and finds
/// targets through one index of the hierarchy, so a crowd of players
/// blending several clips each allocates little and scans the world once.
/// A player with no layers takes exactly the path it took before there
/// were layers.
///
/// The clips' events are crossed and dropped: [`advance_firing`] is this
/// with them handed out.
pub fn advance(world: &mut World, clips: &mut AnimationClips, delta: f32) {
    advance_firing(world, clips, delta, &mut FiredEvents::default());
}

/// [`advance`], adding to `fired` the events the players' clocks crossed —
/// each fired once, as its clock passes it, at the weight its clip has at
/// that moment, when that is above its threshold
/// ([`ClipEvent::min_weight`](fanalor_assets::ClipEvent::min_weight)) —
/// and the sounds they play, each target found under its player.
///
/// Wherever clips advance: the game's loop calls it after the tick, and
/// hands the events to the next frame's (`Tick::clip_events`).
pub fn advance_firing(
    world: &mut World,
    clips: &mut AnimationClips,
    delta: f32,
    fired: &mut FiredEvents,
) {
    let mut due = Vec::new();
    let mut stacked = Vec::new();
    let mut picks = Vec::new();
    let mut crossings: Vec<Crossing> = Vec::new();
    let mut crossed: Vec<(Entity, Range<usize>)> = Vec::new();
    for (entity, player) in world.query_mut::<AnimationPlayer>() {
        let first = crossings.len();
        if player.is_layered() {
            let frames = layered::step(player, clips, delta, &mut picks, &mut crossings);
            stacked.push((entity, frames));
        } else if let Some(frame) = step(player, clips, delta, &mut picks, &mut crossings) {
            due.push((entity, frame));
        }
        if crossings.len() > first {
            crossed.push((entity, first..crossings.len()));
        }
    }
    if due.is_empty() && stacked.is_empty() && crossed.is_empty() {
        return;
    }
    // Writing values moves no parent link: one index serves the frame.
    let children = Children::of(world);
    // After the poses are written, so a sound's target is where it is
    // drawn; the order the players were run in, each player's as crossed.
    write_all(world, clips, &children, &picks, due, stacked);
    for (player, range) in crossed {
        hand_out(world, clips, &children, player, &crossings[range], fired);
    }
}

/// Samples, mixes and writes every player's frame: the ones without layers,
/// then the layered ones.
fn write_all(
    world: &mut World,
    clips: &AnimationClips,
    children: &Children,
    picks: &[Pick],
    due: Vec<(Entity, Frame)>,
    stacked: Vec<(Entity, layered::Frames)>,
) {
    let mut buffers = Buffers::default();
    for (entity, frame) in due {
        write(world, clips, children, picks, &mut buffers, entity, frame);
    }
    if stacked.is_empty() {
        return;
    }
    let mut more = layered::Buffers::default();
    for (entity, frames) in stacked {
        layered::write(
            world,
            clips,
            children,
            picks,
            &mut buffers,
            &mut more,
            entity,
            frames,
        );
    }
}

/// Samples, mixes and writes one player's frame, and warns of what it
/// found nothing to write to.
fn write<'c>(
    world: &mut World,
    clips: &'c AnimationClips,
    children: &Children,
    picks: &[Pick],
    buffers: &mut Buffers<'c>,
    entity: Entity,
    frame: Frame,
) {
    let mut sampled = sample_frame(clips, picks, buffers, frame, false);
    let pose = buffers.result(&sampled);
    let missed = pose.apply_through(world, entity, children);
    let Some(player) = world.get_mut::<AnimationPlayer>(entity) else {
        return;
    };
    keep(player, &mut sampled, &buffers.mixed);
    report(player, sampled.fading, &buffers.incoming, &missed);
}
