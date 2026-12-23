//! Whether a scene source is near enough to its listener to hold a voice.
//!
//! A positional source beyond its range is silent (d046's falloff reaches
//! zero there), so a voice playing it is a mixer slot spent on nothing.
//! Past its range it gives the voice back and is kept *virtual* — its
//! place in the clip carried on by its [`Timeline`](super::timeline) — and
//! takes one again when it comes back: Unity's and FMOD's virtual voices
//! (docs/decisions/d163-*.md).

use super::mix::{positional, Ears, Loudness, Place};

/// How far past its range, as a multiple of it, a source holding a voice
/// lets it go. Between the range and this it keeps what it has: a voice
/// once let go is taken again only inside the range, so a listener
/// standing at the edge does not take and give one back every frame.
///
/// A tenth of the range: in units of the range, so it is the same band
/// for pixels and for metres. Nothing is heard in it — the falloff is
/// already zero at the range — so the voice it keeps costs a slot and
/// no sound.
pub(super) const LET_GO: f32 = 1.1;

/// Whether a source of `loudness` at `at` should hold a voice, heard
/// through `ears`, given whether it `held` one last frame.
///
/// Always, for a source that is not positional (range zero: heard
/// everywhere, the music's case) and for one with no listener of its
/// dimension (it plays flat). A distance that is not a number keeps what
/// it had: such a place is heard silent and said (`not_finite.rs`), and
/// whether it holds a voice is not the place to say it again.
pub(super) fn in_reach(loudness: impl Into<Loudness>, at: Place, ears: &Ears, held: bool) -> bool {
    let loudness = loudness.into();
    if !positional(loudness) {
        return true;
    }
    let distance = match (at, ears.plane, ears.space) {
        (Place::Plane(at), Some(listener), _) => at.distance(listener),
        (Place::Space(at), _, Some(listener)) => at.distance(listener.position),
        _ => return true,
    };
    if !distance.is_finite() {
        return held;
    }
    if held {
        distance <= loudness.range * LET_GO
    } else {
        distance < loudness.range
    }
}
