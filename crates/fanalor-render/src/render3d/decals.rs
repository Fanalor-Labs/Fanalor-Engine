//! Decals: boxes in the world that paint the surfaces inside them — a
//! footprint, a scorch, the ring of an area — before the light falls on
//! them, so the sun, the shadows and the lamps do as on the surface itself.
//!
//! Each instance of a mesh names the set of them it takes
//! ([`Instance3D::set_decals`](super::Instance3D::set_decals)), as it names
//! its lights; the lit shader (`decals3d.wgsl`) lays them over what
//! `surface()` returned. Their pictures are drawn into one atlas with its
//! levels ([`atlas`]), so the surface reads one texture for all of them.

mod atlas;
mod instance;
mod pass;
mod sets;
mod uniform;

pub use instance::{DecalInstance3D, DecalRefused, DecalShows3D};
pub(super) use pass::DecalPass3D;
pub use sets::{DecalSets3D, MAX_DECAL_SETS};

use crate::texture::{Texture, TextureUse};

/// How many decals one view draws: what its block holds beside the sets on
/// WebGL2, and the bits of a set.
pub const MAX_DECALS: usize = 64;

/// How many decals one mesh instance takes.
pub const DECALS_PER_INSTANCE: usize = 16;

/// Every decal of a frame, and what the instances' sets hold.
#[derive(Debug, Clone, Copy, Default)]
pub struct Decals3D<'a> {
    /// The decals, in the order they are laid: a later one covers an
    /// earlier. [`MAX_DECALS`] at most; any past it is not drawn.
    pub decals: &'a [DecalInstance3D],
    /// The pictures they show, by the index in
    /// [`DecalShows3D::Picture`].
    pub pictures: &'a [&'a Texture],
    /// Which decals each set holds: [`DecalSets3D::masks`].
    pub sets: &'a [u64],
}

impl Decals3D<'_> {
    /// No decal.
    pub const NONE: Self = Self {
        decals: &[],
        pictures: &[],
        sets: &[],
    };

    /// What a decal reads its picture as, and its smaller levels are made
    /// for: a colour seen through its alpha.
    pub const READ_AS: TextureUse = TextureUse::Translucent;
}
