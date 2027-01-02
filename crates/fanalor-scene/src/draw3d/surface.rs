//! What a 3D draw's surface is: the default white standard, a material
//! file's, or one a [`Sprite3D`](crate::Sprite3D) makes of its fields.

use fanalor_assets::{AssetPath, Handle, Material, TextureSizes, Textures};
use fanalor_render::glam::Vec2;
use fanalor_render::render3d::{AlphaClass, AlphaMode, StandardSurface, UvTransform};
use fanalor_render::Texture;

use crate::sprite3d::SpriteAlpha3D;

/// The surface a [`Draw3D`](super::Draw3D) is drawn through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DrawSurface3D {
    /// The default white standard: a mesh with no material, or one whose
    /// material will not draw.
    #[default]
    Default,
    /// A `.material.ron`'s surface, by handle.
    Material(Handle<Material>),
    /// A sprite's, made of its texture, frame and modes.
    Sprite(SpriteSurface3D),
}

impl DrawSurface3D {
    /// The material file's handle, for a draw through one.
    pub fn material(&self) -> Option<Handle<Material>> {
        match self {
            Self::Material(handle) => Some(*handle),
            _ => None,
        }
    }
}

/// The standard surface a [`Sprite3D`](crate::Sprite3D) draws through:
/// what sprites share to be one instanced draw — their colour, size and
/// placement are each instance's own. Its numbers are kept as bits, so it
/// hashes and compares exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpriteSurface3D {
    /// The image; `None` for a sprite of colour alone.
    pub texture: Option<Handle<Texture>>,
    /// The frame's place in the image: UV offset then scale, as bits.
    uv: [u32; 4],
    /// The mask's cutoff as bits, or `None` blended.
    cutoff: Option<u32>,
    /// Lit, or drawn as it is.
    pub shaded: bool,
    /// Both faces drawn.
    pub double_sided: bool,
}

impl SpriteSurface3D {
    /// The surface of a sprite showing `texture`'s part from `uv_offset`,
    /// `uv_scale` of it across, cut or blended by `alpha` — a cutoff that
    /// is not a number in 0..=1 is clamped to it, the default where it is
    /// not finite.
    pub fn new(
        texture: Option<Handle<Texture>>,
        (uv_offset, uv_scale): (Vec2, Vec2),
        alpha: SpriteAlpha3D,
        shaded: bool,
        double_sided: bool,
    ) -> Self {
        let cutoff = match alpha {
            SpriteAlpha3D::Mask(cutoff) if cutoff.is_finite() => Some(cutoff.clamp(0.0, 1.0)),
            SpriteAlpha3D::Mask(_) => Some(AlphaMode::DEFAULT_CUTOFF),
            SpriteAlpha3D::Blend => None,
        };
        Self {
            texture,
            uv: [uv_offset.x, uv_offset.y, uv_scale.x, uv_scale.y].map(f32::to_bits),
            cutoff: cutoff.map(f32::to_bits),
            shaded,
            double_sided,
        }
    }

    /// Whether it shows the whole image and not a frame of it: then it may
    /// sample the image's smaller levels.
    pub fn is_whole(&self) -> bool {
        self.uv.map(f32::from_bits) == [0.0, 0.0, 1.0, 1.0]
    }

    /// Its alpha, as the standard surface has it.
    pub fn alpha(&self) -> AlphaMode {
        match self.cutoff {
            Some(bits) => AlphaMode::Mask(f32::from_bits(bits)),
            None => AlphaMode::Blend,
        }
    }

    /// What its alpha does to its pipeline.
    pub fn alpha_class(&self) -> AlphaClass {
        AlphaClass::of(self.alpha())
    }

    /// The standard surface it draws as: white (the instance's tint is the
    /// sprite's colour), a rough dielectric when shaded — Godot's
    /// sprite material, roughness 1 — unlit otherwise, the frame as the
    /// UV transform.
    pub fn standard(&self) -> StandardSurface {
        let [ox, oy, sx, sy] = self.uv.map(f32::from_bits);
        StandardSurface {
            roughness: 1.0,
            alpha: self.alpha(),
            double_sided: self.double_sided,
            unlit: !self.shaded,
            // A flat card, often turned to the camera: it would darken what
            // it stands before along its edges, and not by any shape of its.
            ambient_occlusion: false,
            uv_transform: UvTransform {
                offset: [ox, oy],
                scale: [sx, sy],
                rotation: 0.0,
            },
            ..StandardSurface::DEFAULT
        }
    }
}

/// Where a 3D draw list finds an image by path and its size: the
/// [`Textures`] store, or a test's stand-in.
pub trait SpriteImages3D: TextureSizes {
    /// The handle `path` is loaded under, if it is.
    fn find(&self, path: &AssetPath) -> Option<Handle<Texture>>;
}

impl SpriteImages3D for Textures {
    fn find(&self, path: &AssetPath) -> Option<Handle<Texture>> {
        self.by_path_handle(path)
    }
}
