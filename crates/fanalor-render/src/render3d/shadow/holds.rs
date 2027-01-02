//! What the shadow map holds from shot to shot: the sun's cascades, the
//! lamps' layer, and when each is let go.

use super::settings::MAX_CASCADES;

/// How many shots in a row may draw no shadow before the map is let go:
/// a game that turns its shadows off gives its memory back, one that has a
/// shot without them now and then (an overlay of another world) keeps it.
/// The sun's layers and the lamps' are counted apart.
pub const KEEP_IDLE_SHOTS: u32 = 120;

/// The fewest layers a map is made with: GL makes a texture of one layer a
/// plain 2D texture, which cannot be viewed as the array the shader
/// declares (`wgpu-hal`'s GLES `get_info_from_desc`), so one cascade still
/// gets two layers.
const MIN_LAYERS: usize = 2;

/// Layers GL takes for a cube: a square texture of six is made one
/// (`wgpu-hal`'s GLES `get_info_from_desc`, too), which is no array.
const CUBE_LAYERS: usize = 6;

// Every cascade and the lamps' layer are fewer than a cube's faces: no map
// can have six, whatever is asked.
const _: () = assert!(MAX_CASCADES + 1 < CUBE_LAYERS);

/// What a shadow map has layers for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct ShadowLayers {
    /// How many of the sun's cascades, [`MAX_CASCADES`] at most.
    pub cascades: usize,
    /// Whether it has the lamps' layer: the last.
    pub lamps: bool,
}

impl ShadowLayers {
    /// How many layers that is: two at least, and never six.
    pub fn count(self) -> usize {
        let cascades = self.cascades.min(MAX_CASCADES);
        if self.lamps {
            cascades.max(MIN_LAYERS - 1) + 1
        } else {
            cascades.max(MIN_LAYERS)
        }
    }

    /// The lamps' layer, when it has one: the last.
    pub fn lamp_layer(self) -> Option<usize> {
        self.lamps.then(|| self.count() - 1)
    }

    /// How many cascades its layers can take: a second, where one was
    /// asked and GL wanted two.
    fn room(self) -> usize {
        self.count() - usize::from(self.lamps)
    }

    /// Whether a map of these can be drawn as one of `wanted`: with the
    /// lamps' layer or without it alike, since it is the last.
    fn serves(self, wanted: Self) -> bool {
        self.lamps == wanted.lamps && self.room() >= wanted.cascades
    }
}

/// How long since each part of the map was drawn.
#[derive(Debug, Default)]
pub(super) struct ShadowIdle {
    /// Shots since the sun last cast.
    sun: u32,
    /// Shots since a lamp last did.
    lamps: u32,
}

impl ShadowIdle {
    /// What the map should hold for a shot drawing `asked`, when it holds
    /// `held` (`None` for no map): what is asked, and what the last
    /// [`KEEP_IDLE_SHOTS`] shots drew. `held` itself while it serves; `None`
    /// when nothing is asked and nothing is kept.
    pub fn next(
        &mut self,
        held: Option<ShadowLayers>,
        asked: ShadowLayers,
    ) -> Option<ShadowLayers> {
        let count = |idle: &mut u32, drawn: bool| {
            *idle = if drawn { 0 } else { idle.saturating_add(1) };
            *idle < KEEP_IDLE_SHOTS
        };
        let keep_sun = count(&mut self.sun, asked.cascades > 0);
        let keep_lamps = count(&mut self.lamps, asked.lamps);
        let had = held.unwrap_or_default();
        let wanted = ShadowLayers {
            cascades: if keep_sun {
                asked.cascades.max(had.cascades)
            } else {
                0
            },
            lamps: asked.lamps || (keep_lamps && had.lamps),
        };
        if wanted == ShadowLayers::default() {
            return None;
        }
        // Cascades no sun has drawn into for a while are given back where
        // the lamps keep the map.
        match held {
            Some(held) if held.serves(wanted) && (keep_sun || held.cascades == 0) => Some(held),
            _ => Some(wanted),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn layers(cascades: usize, lamps: bool) -> ShadowLayers {
        ShadowLayers { cascades, lamps }
    }

    #[test]
    fn no_map_has_one_layer_or_six_whatever_casts() {
        let mut seen = Vec::new();
        for cascades in 0..=MAX_CASCADES + 3 {
            for lamps in [false, true] {
                let held = layers(cascades, lamps);
                let count = held.count();
                assert!((2..CUBE_LAYERS).contains(&count), "{held:?}: {count}");
                assert_eq!(held.lamp_layer(), lamps.then_some(count - 1));
                assert!(held.room() >= cascades.min(MAX_CASCADES));
                seen.push(count);
            }
        }
        assert_eq!(seen.iter().max(), Some(&5), "four cascades and the lamps");
        // No layer is added for lamps that are not there.
        for cascades in 0..=MAX_CASCADES {
            assert_eq!(layers(cascades, false).count(), cascades.max(2));
        }
    }

    #[test]
    fn a_map_keeps_what_was_lately_drawn_and_gives_the_rest_back() {
        let mut idle = ShadowIdle::default();
        assert_eq!(idle.next(None, layers(0, false)), None);
        let sun = idle.next(None, layers(3, false));
        assert_eq!(sun, Some(layers(3, false)));
        // Lamps that start casting add their layer; a view of fewer
        // cascades, or of none, keeps the map.
        let both = idle.next(sun, layers(3, true));
        assert_eq!(both, Some(layers(3, true)));
        assert_eq!(idle.next(both, layers(1, true)), both);
        assert_eq!(idle.next(both, layers(0, true)), both);
        assert_eq!(idle.next(both, layers(3, false)), both);
        // The lamps' layer goes once no shot has had one for a while...
        let mut held = both;
        for _ in 0..KEEP_IDLE_SHOTS {
            held = idle.next(held, layers(3, false));
        }
        assert_eq!(held, Some(layers(3, false)));
        // ...the sun's when only lamps are left, and all with neither.
        held = both;
        for _ in 0..KEEP_IDLE_SHOTS {
            held = idle.next(held, layers(0, true));
        }
        assert_eq!(held, Some(layers(0, true)));
        for shot in 0..KEEP_IDLE_SHOTS {
            assert!(held.is_some(), "shot {shot}");
            held = idle.next(held, layers(0, false));
        }
        assert_eq!(held, None);
    }

    #[test]
    fn two_cascades_fit_where_one_was_made_with_two_layers() {
        let mut idle = ShadowIdle::default();
        let one = idle.next(None, layers(1, false));
        assert_eq!(idle.next(one, layers(2, false)), one);
        assert_eq!(idle.next(one, layers(3, false)), Some(layers(3, false)));
    }
}
