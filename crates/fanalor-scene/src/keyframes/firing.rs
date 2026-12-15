//! A player's clocks turned into the events they crossed this frame, each
//! weighed — by its share of a synced blend, by its fade at the event's
//! moment, by its layer — and the ones above their threshold handed out.
//!
//! Unreal's blending rules: an event fires when its clip's weight at its
//! moment is above the event's `min_weight`, and of a synced set only the
//! leader's fire — the heaviest clip with events — a walk and a run mixed
//! are one gait, and do not step twice.

use fanalor_assets::{AssetPath, Handle};
use fanalor_ecs::{Entity, World};

use super::clip::AnimationClip;
use super::clock::Moved;
use super::crossing::{crossed, Span};
use super::fade::Fade;
use super::fired::{ClipEventFired, ClipSoundDue, FiredEvents};
use super::store::AnimationClips;
use super::synced::SyncedClips;
use super::target::Children;

/// One event a clock crossed this frame, its weight not yet final.
#[derive(Debug, Clone)]
pub(super) struct Crossing {
    /// The clip, as the player names it.
    pub clip: AssetPath,
    pub handle: Handle<AnimationClip>,
    /// Which of the clip's events.
    pub event: usize,
    /// How far through the frame it was crossed, `0..=1`.
    pub fraction: f32,
    /// Its weight so far.
    pub weight: f32,
    /// Whether it is on the side a fade fades out.
    pub outgoing: bool,
}

/// The events clip `path` (`handle`) crossed in `moved`, onto `out`.
/// `fresh`: the clock's first move since it started.
pub(super) fn of_clip(
    clips: &AnimationClips,
    path: &AssetPath,
    handle: Handle<AnimationClip>,
    moved: Moved,
    fresh: bool,
    outgoing: bool,
    out: &mut Vec<Crossing>,
) {
    let clip = clips.get(handle);
    if clip.events.is_empty() {
        return;
    }
    let length = clip.duration();
    let span = Span {
        moved,
        length,
        looping: clip.looping,
        fresh,
    };
    crossed(
        &clip.events,
        &span,
        |t| t.clamp(0.0, length.max(0.0)),
        |event, fraction| {
            out.push(Crossing {
                clip: path.clone(),
                handle,
                event,
                fraction,
                weight: 1.0,
                outgoing,
            });
        },
    );
}

/// The events the leader of `set` crossed as its phase moved (`moved`,
/// from `played_before` lengths played; `fresh`, its first move since it
/// started), onto `out`, at the leader's share of the set's weight.
///
/// The leader is the heaviest clip *that has events*: Unreal's sync
/// leader, the heaviest member, with a clip that says nothing — an idle —
/// left out, so a slow walk mixed mostly with an idle still steps. Its
/// events weigh its own share (its weight over the set's total), so
/// `min_weight` still gates them. A tie goes to the first.
///
/// A clip that does not loop, in a set that does, fires through its one
/// play forward, and holds silent after.
pub(super) fn of_synced(
    set: &SyncedClips,
    clips: &mut AnimationClips,
    moved: Moved,
    played_before: f32,
    fresh: bool,
    outgoing: bool,
    out: &mut Vec<Crossing>,
) {
    let mut total = 0.0;
    let mut leader: Option<(usize, f32, Handle<AnimationClip>)> = None;
    for (i, (path, &weight)) in set.clips().iter().zip(set.weights()).enumerate() {
        if !(weight.is_finite() && weight > 0.0) {
            continue;
        }
        let handle = clips.load(path);
        let clip = clips.get(handle);
        if clip.is_empty() {
            continue;
        }
        total += weight;
        if !clip.events.is_empty() && leader.is_none_or(|(_, best, _)| weight > best) {
            leader = Some((i, weight, handle));
        }
    }
    let Some((i, weight, handle)) = leader else {
        return;
    };
    let set_loops = set.looping(clips);
    let clip = clips.get(handle);
    let span = if clip.looping || !set_loops {
        Span {
            moved,
            length: 1.0,
            looping: clip.looping,
            fresh,
        }
    } else if moved.to > moved.from {
        // Its one play is the set's first length, counted in `played`.
        Span {
            moved: Moved {
                from: played_before,
                to: set.played(),
            },
            length: 1.0,
            looping: false,
            fresh,
        }
    } else {
        return;
    };
    let length = clip.duration();
    let share = weight / total;
    let path = &set.clips()[i];
    crossed(
        &clip.events,
        &span,
        |t| {
            if length > 0.0 {
                t.clamp(0.0, length) / length
            } else {
                0.0
            }
        },
        |event, fraction| {
            out.push(Crossing {
                clip: path.clone(),
                handle,
                event,
                fraction,
                weight: share,
                outgoing,
            });
        },
    );
}

/// Weighs `crossings` by `fade`, which was `elapsed` seconds in at the
/// start of a frame `delta` long: the side faded in by its weight at each
/// event's moment, the side faded out by the rest.
pub(super) fn weigh_fade(crossings: &mut [Crossing], fade: &Fade, elapsed: f32, delta: f32) {
    let delta = if delta.is_finite() {
        delta.max(0.0)
    } else {
        0.0
    };
    for crossing in crossings {
        let incoming = fade.weight_at(elapsed + crossing.fraction * delta);
        crossing.weight *= if crossing.outgoing {
            1.0 - incoming
        } else {
            incoming
        };
    }
}

/// Hands out `player`'s `crossings` that weigh more than their threshold
/// onto `fired`, each sound with its target found under the player.
pub(super) fn hand_out(
    world: &World,
    clips: &AnimationClips,
    children: &Children,
    player: Entity,
    crossings: &[Crossing],
    fired: &mut FiredEvents,
) {
    for crossing in crossings {
        let Some(event) = clips.get(crossing.handle).events.get(crossing.event) else {
            continue;
        };
        // Above, not at: a weight that is not a number never fires.
        let fires = crossing.weight > event.min_weight;
        if !fires {
            continue;
        }
        fired.events.push(ClipEventFired {
            player,
            clip: crossing.clip.clone(),
            name: event.name.clone(),
            arg: event.arg.clone(),
            weight: crossing.weight,
        });
        if let Some(sound) = &event.sound {
            fired.sounds.push(ClipSoundDue {
                player,
                at: children.resolve(world, player, &event.target),
                target: event.target.clone(),
                clip: crossing.clip.clone(),
                sound: sound.clone(),
            });
        }
    }
}
