//! The decals' pictures in one texture: where each is ([`cells`]), and the
//! texture, drawn into as they come and change.
//!
//! Every cell is a square of a power of two on a multiple of its side, the
//! picture stretched over all of it. So each of its levels lies on whole
//! texels of the atlas' level, down to one, and a reader that stays half a
//! texel of its level from the cell's sides never takes in a neighbour: no
//! border to draw, and none to grow with the level.

mod cells;
mod draw;

pub(super) use cells::{Cell, Cells, KEPT_FOR};
pub(super) use draw::Atlas;
