//! Keys copied off a clip and pasted at the playhead.

use fanalor_scene::keyframes::target::canonical;
use fanalor_scene::keyframes::{Ease, Property, Track, Value};
use fanalor_scene::{AnimationClip, AnimationClips};

use super::Timeline;

/// Keys closer than this to the playhead are "at" it, for a copy.
const AT: f32 = 0.005;

/// One key on the timeline's clipboard: which track it came from and what
/// it held. Every key copied is at one time — the selected key, or a column
/// at the playhead — so a paste puts them all at the playhead.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CopiedKey {
    /// The track it came from, by place: a paste into the same clip goes
    /// back to it, even beside another track of the same target and
    /// property.
    pub track: usize,
    /// The track's target, as the track named it.
    pub target: String,
    /// The track's property.
    pub property: Property,
    /// What it held.
    pub value: Value,
    /// Its ease.
    pub ease: Ease,
}

impl Timeline {
    /// Copies the open clip's selected key — or, none selected, every key
    /// at the playhead. Answers how many.
    pub fn copy_keys(&mut self, clips: &mut AnimationClips) -> usize {
        let Some(path) = self.open.clone() else {
            return 0;
        };
        let handle = clips.load(&path);
        let copied = copy(clips.get(handle), self.selected, self.playhead);
        if copied.is_empty() {
            log::info!("no key selected, nor at the playhead, to copy");
            return 0;
        }
        self.copied = copied;
        self.copied.len()
    }

    /// Pastes the keys copied at the playhead of the open clip, selecting
    /// the last. Answers whether it pasted any.
    pub fn paste_keys(&mut self, clips: &mut AnimationClips) -> bool {
        let Some(path) = self.open.clone() else {
            return false;
        };
        if self.copied.is_empty() || super::read_only(clips, &path, "pasted into") {
            return false;
        }
        let handle = clips.load(&path);
        let into = self.selected.map(|(t, _)| t);
        let landed = paste(clips.get_mut(handle), &self.copied, self.playhead, into);
        self.selected = landed.last().copied();
        self.dirty.insert(path);
        true
    }

    /// Copies, then deletes, what [`copy_keys`](Self::copy_keys) would copy:
    /// the selected key, or every key at the playhead. Answers how many.
    pub fn cut_keys(&mut self, clips: &mut AnimationClips) -> usize {
        let Some(path) = self.open.clone() else {
            return 0;
        };
        if super::read_only(clips, &path, "cut from") {
            return 0;
        }
        let cut = self.copy_keys(clips);
        if cut == 0 {
            return 0;
        }
        let handle = clips.load(&path);
        let clip = clips.get_mut(handle);
        // One key per track at most: removing one moves no other's index.
        for (t, k) in picked(clip, self.selected, self.playhead) {
            clip.tracks[t].keys.remove(k);
        }
        self.selected = None;
        self.dirty.insert(path);
        cut
    }

    /// Deletes the open clip's selected key. Answers whether there was one.
    pub fn delete_key(&mut self, clips: &mut AnimationClips) -> bool {
        let (Some(path), Some((t, k))) = (self.open.clone(), self.selected) else {
            return false;
        };
        if super::read_only(clips, &path, "deleted from") {
            return false;
        }
        let handle = clips.load(&path);
        let Some(track) = clips.get_mut(handle).tracks.get_mut(t) else {
            return false;
        };
        if k >= track.keys.len() {
            return false;
        }
        track.keys.remove(k);
        self.selected = None;
        self.dirty.insert(path);
        true
    }
}

/// The keys to copy: the selected key, or with none selected every key at
/// the playhead — a column of the pose there. Empty when there is none.
pub(crate) fn copy(
    clip: &AnimationClip,
    selected: Option<(usize, usize)>,
    playhead: f32,
) -> Vec<CopiedKey> {
    picked(clip, selected, playhead)
        .into_iter()
        .map(|(t, k)| {
            let (track, key) = (&clip.tracks[t], &clip.tracks[t].keys[k]);
            CopiedKey {
                track: t,
                target: track.target.clone(),
                property: track.property,
                value: key.value,
                ease: key.ease,
            }
        })
        .collect()
}

/// Where the keys a copy takes are, as (track, key): the selected key, or
/// every track's key at the playhead — at most one per track.
fn picked(
    clip: &AnimationClip,
    selected: Option<(usize, usize)>,
    playhead: f32,
) -> Vec<(usize, usize)> {
    match selected {
        Some((t, k)) => clip
            .tracks
            .get(t)
            .filter(|track| k < track.keys.len())
            .map(|_| (t, k))
            .into_iter()
            .collect(),
        None => clip
            .tracks
            .iter()
            .enumerate()
            .filter_map(|(t, track)| {
                track
                    .keys
                    .iter()
                    .position(|key| (key.time - playhead).abs() < AT)
                    .map(|k| (t, k))
            })
            .collect(),
    }
}

/// Pastes `copied` at `playhead`, replacing a key already there. One key
/// goes into the `into` track when that track animates the same property —
/// a position copied off one entity pasted onto another's. Otherwise each
/// goes back to the track it came from, if that track is still there and
/// still its target's property, or else into the track of its target and
/// property, made if the clip has none. Answers where each landed, as
/// (track, key).
pub(crate) fn paste(
    clip: &mut AnimationClip,
    copied: &[CopiedKey],
    playhead: f32,
    into: Option<usize>,
) -> Vec<(usize, usize)> {
    let single = match (copied, into) {
        ([one], Some(t)) => clip
            .tracks
            .get(t)
            .filter(|track| track.property == one.property)
            .map(|_| t),
        _ => None,
    };
    let time = playhead.max(0.0);
    let mut landed = Vec::with_capacity(copied.len());
    for key in copied {
        let own = clip.tracks.get(key.track).is_some_and(|track| {
            track.property == key.property && canonical(&track.target) == canonical(&key.target)
        });
        let t = match (single, own) {
            (Some(t), _) => t,
            (None, true) => key.track,
            (None, false) => track_for(clip, &key.target, key.property),
        };
        let track = &mut clip.tracks[t];
        let k = track.set_key(time, key.value);
        track.keys[k].ease = key.ease;
        landed.push((t, k));
    }
    landed
}

/// The track of `target`'s `property`, made at the end if there is none.
pub(crate) fn track_for(clip: &mut AnimationClip, target: &str, property: Property) -> usize {
    let wanted = canonical(target);
    match clip
        .tracks
        .iter()
        .position(|t| t.property == property && canonical(&t.target) == wanted)
    {
        Some(t) => t,
        None => {
            clip.tracks.push(Track::new(wanted.into_owned(), property));
            clip.tracks.len() - 1
        }
    }
}

#[cfg(test)]
mod tests;
