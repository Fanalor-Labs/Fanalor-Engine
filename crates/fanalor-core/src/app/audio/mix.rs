//! Where a source is, and how loud and where in the ears it is heard.
//!
//! A source is heard by the listener of its own dimension: a 2D one by
//! [`spatial`]'s pan in the plane from the 2D listener, a 3D one by
//! [`spatial3d`] from the 3D listener's frame. Neither borrows the other's
//! ears; with none of its own a source plays unpositioned. One with no
//! transform at or above it is 2D, at the origin, as a listener with none
//! is (docs/decisions/158-*.md).

use fanalor_audio::{spatial, spatial3d};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::audio_listener::{self, Ears3D};
use fanalor_scene::hierarchy::{self, Dimension};
use fanalor_scene::AudioSource;

/// Where a source is, in the dimension it is placed in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Place {
    /// A world point in the plane: also where a source with no transform
    /// at or above it is, at the origin.
    Plane(Vec2),
    /// A world point in 3D, metres.
    Space(Vec3),
}

impl Place {
    /// The dimension it is placed in.
    pub(super) fn dimension(self) -> Dimension {
        match self {
            Self::Plane(_) => Dimension::D2,
            Self::Space(_) => Dimension::D3,
        }
    }

    /// Whether it is a point at all: no NaN, no infinity.
    pub(super) fn is_finite(self) -> bool {
        match self {
            Self::Plane(at) => at.is_finite(),
            Self::Space(at) => at.is_finite(),
        }
    }
}

/// The listeners a frame hears through, one per dimension.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Ears {
    /// The 2D listener's world position.
    pub(super) plane: Option<Vec2>,
    /// The 3D listener's frame.
    pub(super) space: Option<Ears3D>,
}

impl Ears {
    /// The active listener of each dimension in `world`, as it is now.
    pub(super) fn of(world: &World) -> Self {
        Self {
            plane: audio_listener::position(world),
            space: audio_listener::ears_3d(world),
        }
    }

    /// Whether a listener of `dimension` is there.
    pub(super) fn has(&self, dimension: Dimension) -> bool {
        match dimension {
            Dimension::D2 => self.plane.is_some(),
            Dimension::D3 => self.space.is_some(),
        }
    }

    /// Whether `dimension`'s listener is there and its frame is not finite:
    /// ears that point nowhere, which hear its positional sources silent.
    pub(super) fn not_finite(&self, dimension: Dimension) -> bool {
        match dimension {
            Dimension::D2 => self.plane.is_some_and(|at| !at.is_finite()),
            Dimension::D3 => self.space.is_some_and(|ears| !ears.is_finite()),
        }
    }
}

/// Where `entity` is in world space, composed through its parents, in the
/// dimension it is heard in ([`audio_listener::heard_in`]: the one it is
/// placed in, and 2D at the origin with no transform at or above it, as
/// for a listener). The ticked pose, as the listener's is: ears and
/// sources ride where the game put them, not where the frame draws a body
/// between ticks (stage 150).
pub(super) fn place_of(world: &World, entity: Entity) -> Place {
    match audio_listener::heard_in(world, entity) {
        Dimension::D2 => {
            Place::Plane(hierarchy::world_matrix_2d(world, entity).transform_point2(Vec2::ZERO))
        }
        Dimension::D3 => Place::Space(Vec3::from(
            hierarchy::world_matrix_3d(world, entity).translation,
        )),
    }
}

/// What a sound brings to its mix before where it is: its own volume and
/// how far it carries. An [`AudioSource`]'s two fields, or a one-shot's
/// placed by `TickAudio::play_at` (`shots.rs`), heard by one rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Loudness {
    /// Linear gain before the distance falloff.
    pub(super) volume: f32,
    /// Where it reaches silence, in its dimension's units; zero or less
    /// (or not a number) is not positional.
    pub(super) range: f32,
}

impl From<&AudioSource> for Loudness {
    fn from(source: &AudioSource) -> Self {
        Self {
            volume: source.volume,
            range: source.range,
        }
    }
}

/// The gain and pan a sound of `loudness`, at `at`, should be heard at
/// through `ears`.
///
/// With no listener of its dimension a sound plays flat: its own volume,
/// centred, rather than falling silent. A scene where every sound vanished
/// because nobody added a component would be a worse answer than one that
/// plays them all, and it is the same call the missing-camera path already
/// makes. A listener or a sound at no finite place is heard silent and
/// centred, and said once (`not_finite.rs`).
pub(super) fn mix_for(loudness: impl Into<Loudness>, at: Place, ears: &Ears) -> (f32, f32) {
    let Loudness { volume, range } = loudness.into();
    match (at, ears.plane, ears.space) {
        (Place::Plane(at), Some(listener), _) => {
            let offset = at - listener;
            let volume = volume * spatial::attenuation(offset.length(), range);
            (volume, spatial::pan(offset.x, range))
        }
        (Place::Space(at), _, Some(listener)) => {
            let local = listener.local(at).to_array();
            let volume = volume * spatial3d::attenuation(local, range);
            (volume, spatial3d::pan(local, range))
        }
        _ => (volume, 0.0),
    }
}

/// The dimension whose missing listener leaves a sound of `loudness`, at
/// `at`, unpositioned — `None` when it is heard positioned, or would not
/// be anyway (a range of zero: not positional).
pub(super) fn unheard(loudness: impl Into<Loudness>, at: Place, ears: &Ears) -> Option<Dimension> {
    let dimension = at.dimension();
    (positional(loudness) && !ears.has(dimension)).then_some(dimension)
}

/// Whether where a sound of `loudness` is changes how it is heard: a range
/// of zero (or one that is not a number) is heard everywhere, at full
/// volume, centred.
pub(super) fn positional(loudness: impl Into<Loudness>) -> bool {
    let range = loudness.into().range;
    range.is_finite() && range > 0.0
}
