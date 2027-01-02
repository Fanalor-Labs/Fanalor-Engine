//! Shadow maps: one directional light a view casts shadows, through a
//! `Depth32Float` array of up to [`MAX_CASCADES`] layers, each an
//! orthographic box around a slice of the view ([`ShadowCascades3D`]), and
//! the point and spot lights chosen to, through tiles of one more layer
//! ([`LampShadows3D`]). Drawn by the surface materials' shadow pass and read
//! by the lit shader through a comparison sampler.

mod cascade;
mod cascades;
mod casters;
mod draw;
mod holds;
mod lamps;
mod map;
mod pass;
mod settings;
mod split;
mod uniform;

pub use cascade::Cascade3D;
pub use cascades::{ShadowCascades3D, MIN_SHADOW_RESOLUTION};
pub use casters::ShadowCasters3D;
pub use holds::KEEP_IDLE_SHOTS;
pub(crate) use lamps::LampsGpu;
pub use lamps::{
    LampCasters3D, LampShadow3D, LampShadowSettings3D, LampShadows3D, LampTile3D, LAMP_GRID,
    LAMP_TILES, POINT_TILES,
};
pub use map::{
    ShadowMap3D, SHADOW_CLEAR, SHADOW_DEPTH_COMPARE, SHADOW_FORMAT, SHADOW_SAMPLE_COMPARE,
};
pub use pass::{ShadowDrawn, ShadowPass3D};
pub use settings::{ShadowSettings3D, MAX_CASCADES};
pub use split::cascade_splits;
pub(crate) use uniform::ShadowGpu;
