//! Which voice a full mixer gives up for a new one.

use std::cmp::Ordering;

use super::Mixer;
use crate::ramp::Ramp;
use crate::voice::Voice;

impl Mixer {
    /// Takes out voices until there is room for `incoming`, and answers
    /// whether there is.
    ///
    /// Stealing rather than refusing the newest: the sound a game just asked
    /// for is tied to something that happened on screen. The one taken is
    /// the one a listener misses least ([`Self::least_kept`]) — Unity's and
    /// FMOD's rule (priority, then audibility), where 23a took the oldest
    /// whatever it was, the music among them (docs/decisions/d163-*.md).
    ///
    /// Except when even that one outranks `incoming` — a higher priority,
    /// and not fading out: then `incoming` is refused, as Unity refuses a
    /// sound when every channel plays a more important one, so a crowd of
    /// placed sounds cannot take the music or the interface's clicks.
    pub(super) fn make_room(&mut self, incoming: &Voice) -> bool {
        while self.voices.len() >= self.capacity {
            let Some(index) = self.least_kept() else {
                return true;
            };
            let least = &self.voices[index];
            if !least.is_stopping() && least.priority() > incoming.priority() {
                return false;
            }
            let stolen = self.voices.remove(index);
            self.retire(stolen);
        }
        true
    }

    /// The voice to give up, in this order: one already fading to its end,
    /// then the lowest [`priority`](crate::PlayParams::priority), then the
    /// one heard least — its gains, its fader and its bus's volume, all as
    /// they are heading — and of equals the oldest.
    fn least_kept(&self) -> Option<usize> {
        self.voices
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| self.keeps(a, b))
            .map(|(index, _)| index)
    }

    /// Whether `a` is kept before `b` (`Greater`), after it (`Less`), or
    /// alike. `min_by` answers the first of equals, which is the oldest.
    fn keeps(&self, a: &Voice, b: &Voice) -> Ordering {
        (!a.is_stopping())
            .cmp(&!b.is_stopping())
            .then(a.priority().cmp(&b.priority()))
            .then(self.heard(a).total_cmp(&self.heard(b)))
    }

    /// How loud `voice` is heading to be in the mix, as a power: its own
    /// level times its bus's, squared. The master multiplies every voice
    /// alike and is left out.
    fn heard(&self, voice: &Voice) -> f32 {
        let bus = self
            .buses
            .get(voice.bus().index())
            .map_or(1.0, Ramp::target);
        voice.heard() * bus * bus
    }
}
