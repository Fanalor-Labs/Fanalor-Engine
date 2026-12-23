//! Where a scene source is in its clip, worked out from the scene's clock
//! rather than read from the mixer: what a source holding no voice keeps
//! (docs/decisions/d163-*.md).
//!
//! [`Audio`](fanalor_audio::Audio) does not report a voice's place, and
//! asking the audio thread would be a round trip per source. The place is
//! the time since the voice began, at its pitch, from where it began, on
//! the scene's clock: the wall clock between frames, which the device's
//! own drifts from by its clock error, a few samples a minute — inaudible
//! for an ambience coming back into earshot. (The frames' clamped delta
//! would not do: it drops whatever of a hitch is past a quarter second,
//! and the mixer does not.)

use fanalor_audio::{Clip, PlayParams};

/// One source's place in its clip, from the scene's clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Timeline {
    /// The scene clock's seconds when it was at `from`.
    since: f64,
    /// Where in the clip it was then, in the clip's own seconds.
    from: f64,
    /// The clip's seconds per second: its pitch, as the mixer reads it.
    speed: f64,
    /// Whether it starts again at its end rather than ending.
    looping: bool,
    /// The clip's length in its own seconds; `None` when it is not known
    /// (a streamed clip whose header declared none).
    length: Option<f64>,
}

impl Timeline {
    /// A source that is at `from` seconds into `clip` at `clock`, played
    /// with `params`.
    pub(super) fn begin(clock: f64, from: f64, clip: &Clip, params: &PlayParams) -> Self {
        let frames = clip.frames();
        Self {
            since: clock,
            from,
            speed: f64::from(params.speed()),
            looping: params.looping,
            length: (frames > 0).then(|| frames as f64 / f64::from(clip.rate())),
        }
    }

    /// Where it is in the clip at `clock`, in the clip's own seconds, or
    /// `None` once a clip that does not loop has played out.
    ///
    /// A looping one is not wrapped here: the clip knows its loop points,
    /// and a voice begun past them wraps itself (`PlayParams::offset`).
    /// One whose length is not known never ends here — and is never out
    /// of earshot ([`knows_length`](Self::knows_length)).
    pub(super) fn at(&self, clock: f64) -> Option<f64> {
        let at = self.from + (clock - self.since).max(0.0) * self.speed;
        match self.length {
            Some(length) if !self.looping && at >= length => None,
            _ => Some(at),
        }
    }
}

impl Timeline {
    /// Whether the clip's length is known, so a place in it can be worked
    /// out. A streamed clip whose header declared no length cannot: past
    /// its real end a seek fails or decodes the whole file to find it, and
    /// a loop would not know where to wrap. Such a source keeps its voice
    /// however far it is, as every source did before (d163).
    pub(super) fn knows_length(&self) -> bool {
        self.length.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(seconds: usize) -> Clip {
        Clip::new(vec![0.0; seconds * 100], 1, 100)
    }

    #[test]
    fn a_loop_goes_on_at_its_pitch_from_where_it_began() {
        let params = PlayParams::new().with_looping(true).with_pitch(2.0);
        let timeline = Timeline::begin(10.0, 0.25, &clip(1), &params);
        assert_eq!(timeline.at(10.0), Some(0.25));
        assert_eq!(
            timeline.at(11.0),
            Some(2.25),
            "looping is the clip's to wrap"
        );
        assert_eq!(timeline.at(9.0), Some(0.25), "never before it began");
    }

    #[test]
    fn a_one_shot_ends_at_its_length() {
        let timeline = Timeline::begin(0.0, 0.0, &clip(2), &PlayParams::new());
        assert_eq!(timeline.at(1.5), Some(1.5));
        assert_eq!(timeline.at(2.0), None);
    }

    #[test]
    fn a_held_pitch_never_moves_and_never_ends() {
        let params = PlayParams::new().with_pitch(0.0);
        let timeline = Timeline::begin(0.0, 0.5, &clip(1), &params);
        assert_eq!(timeline.at(1_000.0), Some(0.5));
    }

    #[test]
    fn a_clip_of_unknown_length_never_ends_here() {
        let timeline = Timeline::begin(0.0, 0.0, &clip(0), &PlayParams::new());
        assert_eq!(timeline.at(1e6), Some(1e6));
    }
}
