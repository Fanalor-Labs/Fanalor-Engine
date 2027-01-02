//! What a custom surface adds to a standard one on the GPU: its shader,
//! its uniform block and its own textures — a picture each, or layers.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::shader::SurfaceShader;
use super::standard::StandardSurface;
use crate::material::BLOCK_SIZE;
use crate::texture::{LayeredTexture, Texture};

/// How a custom texture's bytes are read, as the standard slots are
/// ("Data textures" in docs/api-notes/wgpu.md): a colour through the
/// sRGB view, linear when sampled; data through the raw view, its bytes as
/// written. Godot's `source_color` hint, the other way round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TextureSpace {
    /// A picture: decoded from sRGB.
    #[default]
    Color,
    /// Numbers — noise, a mask, a flow map: read as stored.
    Data,
}

/// One of a custom surface's own textures as its shader is composed: what
/// it is called, and whether it holds layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomSlot<'a> {
    /// What the shader calls it.
    pub name: &'a str,
    /// How many layers it holds, read as a `texture_2d_array` with
    /// `<name>_layers` their count, 0 among them; `None` for one picture, a `texture_2d`.
    pub layers: Option<u32>,
}

impl<'a> CustomSlot<'a> {
    /// One picture called `name`.
    pub const fn picture(name: &'a str) -> Self {
        Self { name, layers: None }
    }

    /// `layers` pictures in one texture called `name`.
    pub const fn layers(name: &'a str, layers: u32) -> Self {
        Self {
            name,
            layers: Some(layers),
        }
    }
}

/// What one of a custom surface's own textures is given, and how it is
/// read: a picture where its shader reads one ([`CustomSlot::picture`]),
/// layers where it reads those ([`CustomSlot::layers`]).
#[derive(Debug, Clone, Copy)]
pub enum CustomImage<'a> {
    /// One picture.
    Picture {
        /// The image.
        texture: &'a Texture,
        /// Colour or data.
        space: TextureSpace,
    },
    /// Several in one texture, made for what reads them.
    Layers(&'a LayeredTexture),
}

impl<'a> CustomImage<'a> {
    /// `texture`, read as a colour.
    pub fn color(texture: &'a Texture) -> Self {
        let space = TextureSpace::Color;
        Self::Picture { texture, space }
    }

    /// `texture`, read as numbers.
    pub fn data(texture: &'a Texture) -> Self {
        let space = TextureSpace::Data;
        Self::Picture { texture, space }
    }

    /// The view of it alone, in its space. A surface samples the one with
    /// the levels made for it, where there are any
    /// ([`SurfaceTextures::views_for`](super::SurfaceTextures::views_for)).
    pub fn view(&self) -> &wgpu::TextureView {
        match self {
            Self::Picture { texture, space } => match space {
                TextureSpace::Color => texture.view(),
                TextureSpace::Data => texture.raw_view(),
            },
            Self::Layers(layers) => layers.view(),
        }
    }

    /// The view `surface` samples it through: with the smaller levels made
    /// for what it reads ([`Texture::view_for`]). Layers have the ones they
    /// were made with.
    pub fn view_for(&self, surface: &StandardSurface) -> &wgpu::TextureView {
        match self {
            Self::Picture { texture, space } => texture.view_for(surface.custom_use(*space)),
            Self::Layers(layers) => layers.view(),
        }
    }

    /// Whether it is layers.
    pub fn is_layered(&self) -> bool {
        matches!(self, Self::Layers(_))
    }
}

/// A custom surface's shading: its checked shader and its uniform block,
/// laid out by its [`Layout`](crate::material::Layout).
#[derive(Debug, Clone, PartialEq)]
pub struct CustomShading {
    /// The composed, checked shader.
    pub shader: Arc<SurfaceShader>,
    /// The material's uniforms as the shader's `material` reads them.
    pub block: [u8; BLOCK_SIZE],
}
