//! Where a source is, and how loud and where in the ears it is heard.
//!
//! A source is heard by the listener of its own dimension: a 2D one by
//! [`spatial`]'s pan in the plane from the 2D listener, a 3D one by
//! [`spatial3d`] from the 3D listener's frame. Neither borrows the other's
//! ears; with none of its own — or no transform at or above it — a source
//! plays unpositioned (docs/decisions/158-*.md).

use fanalor_audio::{spatial, spatial3d};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::audio_listener::{self, Ears3D};
use fanalor_scene::hierarchy::{self, Dimension};
use fanalor_scene::AudioSource;

/// Where a source is, in the dimension it is placed in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Place {
    /// No transform at or above it: nowhere, so heard unpositioned.
    Nowhere,
    /// A world point in the plane.
    Plane(Vec2),
    /// A world point in 3D, metres.
    Space(Vec3),
}

impl Place {
    /// The dimension it is placed in, if any.
    pub(super) fn dimension(self) -> Option<Dimension> {
        match self {
            Self::Nowhere => None,
            Self::Plane(_) => Some(Dimension::D2),
            Self::Space(_) => Some(Dimension::D3),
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
}

/// Where `entity` is in world space, composed through its parents, in the
/// dimension it is placed in ([`hierarchy::placed_in`]). The ticked pose,
/// as the listener's is: ears and sources ride where the game put them,
/// not where the frame draws a body between ticks (stage 150).
pub(super) fn place_of(world: &World, entity: Entity) -> Place {
    match hierarchy::placed_in(world, entity) {
        None => Place::Nowhere,
        Some(Dimension::D2) => {
            Place::Plane(hierarchy::world_matrix_2d(world, entity).transform_point2(Vec2::ZERO))
        }
        Some(Dimension::D3) => Place::Space(Vec3::from(
            hierarchy::world_matrix_3d(world, entity).translation,
        )),
    }
}

/// The gain and pan `source`, at `at`, should be heard at through `ears`.
///
/// With no listener of its dimension — or no place at all — a source plays
/// flat: its own volume, centred, rather than falling silent. A scene where
/// every sound vanished because nobody added a component would be a worse
/// answer than one that plays them all, and it is the same call the
/// missing-camera path already makes.
pub(super) fn mix_for(source: &AudioSource, at: Place, ears: &Ears) -> (f32, f32) {
    match (at, ears.plane, ears.space) {
        (Place::Plane(at), Some(listener), _) => {
            let offset = at - listener;
            let volume = source.volume * spatial::attenuation(offset.length(), source.range);
            (volume, spatial::pan(offset.x, source.range))
        }
        (Place::Space(at), _, Some(listener)) => {
            let local = listener.local(at).to_array();
            let volume = source.volume * spatial3d::attenuation(local, source.range);
            (volume, spatial3d::pan(local, source.range))
        }
        _ => (source.volume, 0.0),
    }
}

/// The dimension whose missing listener leaves `source`, at `at`,
/// unpositioned — `None` when it is heard positioned, or would not be
/// anyway (no place, or a range of zero: not positional).
pub(super) fn unheard(source: &AudioSource, at: Place, ears: &Ears) -> Option<Dimension> {
    let positional = source.range.is_finite() && source.range > 0.0;
    at.dimension()
        .filter(|&dimension| positional && !ears.has(dimension))
}
