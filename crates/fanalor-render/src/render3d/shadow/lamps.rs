//! Point and spot lights' shadows: each light chosen to cast gets tiles
//! of one layer of the shadow map — one for a spot light, six, a cube's
//! faces, for a point light — and a tile is drawn again only when what it
//! would hold changed.
//!
//! [`LampShadows3D`] is the tiles one view asks for, fitted to its lights;
//! [`LampCasters3D`] what is drawn into each. The renderer keeps the tiles
//! drawn by what is in them ([`cells`]), so a tile asked for again — the
//! next frame, by another camera, by another world drawn between — is
//! found rather than drawn.

mod casters;
mod cells;
mod clear;
mod key;
mod pass;
mod settings;
mod tile;
mod uniform;

pub use casters::LampCasters3D;
pub(super) use pass::{LampDraws, LampPass};
pub use settings::LampShadowSettings3D;
pub use tile::{LampShadow3D, LampShadows3D, LampTile3D, LAMP_GRID, LAMP_TILES, POINT_TILES};
pub(crate) use uniform::LampsGpu;
