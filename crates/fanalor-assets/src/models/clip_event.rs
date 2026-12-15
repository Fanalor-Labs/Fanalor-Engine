//! A point on a clip's time that says something when the clip's clock
//! passes it — a footfall, a swing's hit — and the sound it may play.
//!
//! Plain data, here beside the import settings that hold a model's clips'
//! events ([`ModelImport::events`](crate::ModelImport::events)); a
//! `.anim.ron` holds its own (`AnimationClip::events`, in `fanalor-scene`,
//! which re-exports these). When one fires, and at what weight, is the
//! players' business (docs/decisions/175-a-clip-fires-named-events-as-its-clock-passes-them.md).

use serde::{Deserialize, Serialize};

use crate::path::AssetPath;

/// A named moment of a clip: Unity's Animation Event and Bevy's clip
/// event, one string argument; Unreal's notify trigger threshold
/// ([`min_weight`](Self::min_weight)); and Godot's audio track and
/// Unreal's sound notify in [`sound`](Self::sound), since a footstep is the
/// common case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipEvent {
    /// Seconds into the clip. One past the clip's end fires at its end; one
    /// that is not finite is dropped when the clip is read.
    pub time: f32,
    /// What a game matches on: `"footfall"`, `"hit"`.
    pub name: String,
    /// The one argument, as text: which foot, which hand.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub arg: String,
    /// A sound the engine plays at [`target`](Self::target) when it fires.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sound: Option<ClipSound>,
    /// The entity the sound plays at, by its path of names from the player
    /// down, as a track names its target; empty is the player's own entity.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub target: String,
    /// The weight its clip must have at the event's moment — its fade's,
    /// its share of a blend's, its layer's, multiplied — for it to fire:
    /// strictly above this. Zero, the default, fires at any weight but
    /// none (a clip fading in from nothing does not fire on its first
    /// frame).
    #[serde(skip_serializing_if = "is_zero")]
    pub min_weight: f32,
}

/// The sound a [`ClipEvent`] plays where it fires: a one-shot heard as an
/// `AudioSource` with these settings would be, from its target's place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipSound {
    /// The sound file, under the asset root.
    pub clip: Option<AssetPath>,
    /// Linear gain before the distance falloff; `1.0` as recorded.
    pub volume: f32,
    /// How far away it is heard, in its target's dimension's units; zero
    /// or less is not positional (full volume, centred).
    pub range: f32,
    /// The bus it is heard on, by name; empty is the master.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub bus: String,
}

impl Default for ClipEvent {
    fn default() -> Self {
        Self {
            time: 0.0,
            name: String::new(),
            arg: String::new(),
            sound: None,
            target: String::new(),
            min_weight: 0.0,
        }
    }
}

impl Default for ClipSound {
    fn default() -> Self {
        Self {
            clip: None,
            volume: 1.0,
            range: 10.0,
            bus: String::new(),
        }
    }
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

impl ClipEvent {
    /// An event called `name` at `time` seconds, with no argument, sound or
    /// threshold.
    pub fn new(time: f32, name: impl Into<String>) -> Self {
        Self {
            time,
            name: name.into(),
            ..Self::default()
        }
    }

    /// `events` as a player can trust them: the ones whose time is not a
    /// finite number dropped, said in one warning naming `source`, and the
    /// rest in time order — two at one time in the order given.
    ///
    /// A threshold that is not a number is zero; a sound's volume or range
    /// that is not finite, its default — each said in the same warning.
    pub fn checked(mut events: Vec<Self>, source: &str) -> Vec<Self> {
        let before = events.len();
        events.retain(|e| e.time.is_finite());
        let dropped = before - events.len();
        let mut repaired = 0;
        for event in &mut events {
            if event.min_weight.is_nan() {
                event.min_weight = 0.0;
                repaired += 1;
            }
            if let Some(sound) = &mut event.sound {
                let fallback = ClipSound::default();
                if !sound.volume.is_finite() {
                    sound.volume = fallback.volume;
                    repaired += 1;
                }
                if !sound.range.is_finite() {
                    sound.range = fallback.range;
                    repaired += 1;
                }
            }
        }
        let mut said = Vec::new();
        if dropped > 0 {
            said.push(format!(
                "dropped {dropped} event(s) at a time that is not finite"
            ));
        }
        if repaired > 0 {
            said.push(format!(
                "set {repaired} threshold(s), volume(s) or range(s) that were not a number to \
                 the default"
            ));
        }
        if !said.is_empty() {
            log::warn!("{source}: {}", said.join("; "));
        }
        events.sort_by(|a, b| a.time.total_cmp(&b.time));
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_not_written_and_an_event_round_trips() {
        let plain = ClipEvent::new(0.25, "footfall");
        let text = ron::to_string(&plain).expect("writes");
        assert_eq!(text, "(time:0.25,name:\"footfall\")");
        let full = ClipEvent {
            arg: "left".to_owned(),
            sound: Some(ClipSound {
                clip: Some(AssetPath::new("sounds/step.wav").expect("valid")),
                volume: 0.6,
                range: 15.0,
                bus: "sfx".to_owned(),
            }),
            target: "Import/Hips/ThighL/ShinL".to_owned(),
            min_weight: 0.5,
            ..plain
        };
        let text = ron::to_string(&full).expect("writes");
        let back: ClipEvent = ron::from_str(&text).expect("reads");
        assert_eq!(back, full);
        let bare: ClipEvent = ron::from_str("(sound: Some(()))").expect("reads");
        assert_eq!(bare.sound, Some(ClipSound::default()));
    }

    #[test]
    fn a_time_that_is_not_finite_is_dropped_and_the_rest_sorted() {
        let events = vec![
            ClipEvent::new(0.75, "b"),
            ClipEvent::new(f32::NAN, "gone"),
            ClipEvent::new(0.25, "a"),
            ClipEvent::new(f32::INFINITY, "gone"),
            ClipEvent::new(0.75, "c"),
        ];
        let kept = ClipEvent::checked(events, "test");
        let names: Vec<&str> = kept.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "c"], "stable at one time");
    }
}
