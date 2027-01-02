//! A sprite in the 3D world: a texture or an atlas frame drawn as a quad
//! in the 3D pass — the twin of [`Sprite2D`](crate::Sprite2D), Godot's
//! `Sprite3D`.

pub mod quad;
#[cfg(test)]
mod tests;

use fanalor_assets::AssetPath;
use fanalor_render::glam::Vec2;
use fanalor_render::texture::TextureUse;

use crate::draw3d::SpriteSurface3D;

/// How a [`Sprite3D`] turns toward the camera drawing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Billboard3D {
    /// Placed by its entity's rotation: a sign on a wall.
    #[default]
    None,
    /// Turned to lie in the camera's view plane, its up the camera's up:
    /// a particle, a name plate. Godot's `BILLBOARD_ENABLED`.
    Full,
    /// Turned about the world's Y toward the camera, staying upright: a
    /// tree, a character in a 2.5D game. Godot's
    /// `BILLBOARD_FIXED_Y`.
    YAxis,
}

impl Billboard3D {
    /// Whether it is the default, [`None`](Self::None).
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }

    /// Every mode, in the order an inspector lists them.
    pub const ALL: [Self; 3] = [Self::None, Self::Full, Self::YAxis];

    /// What an inspector calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Full => "Full",
            Self::YAxis => "Y axis",
        }
    }
}

/// What a [`Sprite3D`]'s alpha does.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SpriteAlpha3D {
    /// Cut out where the texel's alpha (times `color`'s) is under the
    /// cutoff: depth-written, drawn with the opaque, and able to cast a
    /// shadow — pixel art, foliage. Alpha to coverage under MSAA.
    Mask(f32),
    /// Blended over what is behind, sorted back to front by depth with the
    /// other blended draws; it casts no shadow.
    Blend,
}

impl SpriteAlpha3D {
    /// The default cut: half.
    pub const DEFAULT: Self = Self::Mask(0.5);

    /// Whether it is the default, [`Mask(0.5)`](Self::DEFAULT).
    pub fn is_default(&self) -> bool {
        *self == Self::DEFAULT
    }
}

impl Default for SpriteAlpha3D {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A texture or an atlas frame drawn as a quad in the 3D world, facing
/// its entity's +Z (or the camera, [`billboard`](Self::billboard)),
/// centred on it, `pixel_size` metres per texel, its entity's scale on
/// top.
///
/// Drawn in the 3D pass through a standard surface made from its fields,
/// instanced with every sprite sharing its texture, frame and modes; a
/// blended one is sorted by depth with the other blended draws — it has no
/// `sort_order`, which is 2D's. [`SpriteAnimation`](crate::SpriteAnimation)
/// and the clip properties `SpriteColor` and `SpriteFrame` drive it as
/// they drive a `Sprite2D`. The editor picks it by its pixels.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Sprite3D {
    /// The image, by path. `None` draws `color` alone over a one-metre
    /// square (before the entity's scale) — or, with an atlas naming its
    /// sheet, that sheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<AssetPath>,
    /// The slicing [`frame`](Self::frame) is cut by, by path. `None` draws
    /// the whole texture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub atlas: Option<AssetPath>,
    /// Which frame of the atlas to draw; ignored without one. One past the
    /// last draws the placeholder (warned once), as a `Sprite2D`'s does.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub frame: u32,
    /// Multiplies the texture; linear RGBA. White, the default, is not
    /// written.
    #[serde(default = "white", skip_serializing_if = "is_white")]
    pub color: [f32; 4],
    /// Metres per texel: Godot's default 0.01, so a 64-texel frame is
    /// 0.64 m. Not written at the default.
    #[serde(
        default = "default_pixel_size",
        skip_serializing_if = "is_default_pixel_size"
    )]
    pub pixel_size: f32,
    /// How it turns toward the camera; `None`, the default, not written.
    #[serde(default, skip_serializing_if = "Billboard3D::is_none")]
    pub billboard: Billboard3D,
    /// Cut out or blended; `Mask(0.5)`, the default, not written.
    #[serde(default, skip_serializing_if = "SpriteAlpha3D::is_default")]
    pub alpha: SpriteAlpha3D,
    /// Lit by the scene's lights and shadows; unlit, the default, draws
    /// the texture as it is.
    #[serde(default, skip_serializing_if = "is_no")]
    pub shaded: bool,
    /// Both faces drawn — the default, Godot's; one-sided shows only the
    /// face its +Z looks out of.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub double_sided: bool,
    /// Casts the shadowed sun's shadow — a cut-out of its pixels — when
    /// [`Mask`](SpriteAlpha3D::Mask)ed; a blended sprite never casts.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub cast_shadows: bool,
}

/// The default [`Sprite3D::pixel_size`].
pub const DEFAULT_PIXEL_SIZE: f32 = 0.01;

fn default_pixel_size() -> f32 {
    DEFAULT_PIXEL_SIZE
}

fn is_default_pixel_size(size: &f32) -> bool {
    *size == DEFAULT_PIXEL_SIZE
}

fn white() -> [f32; 4] {
    [1.0; 4]
}

fn is_white(color: &[f32; 4]) -> bool {
    *color == white()
}

fn is_zero(frame: &u32) -> bool {
    *frame == 0
}

fn yes() -> bool {
    true
}

fn is_yes(value: &bool) -> bool {
    *value
}

fn is_no(value: &bool) -> bool {
    !*value
}

impl Default for Sprite3D {
    fn default() -> Self {
        Self {
            texture: None,
            atlas: None,
            frame: 0,
            color: white(),
            pixel_size: DEFAULT_PIXEL_SIZE,
            billboard: Billboard3D::None,
            alpha: SpriteAlpha3D::DEFAULT,
            shaded: false,
            double_sided: true,
            cast_shadows: true,
        }
    }
}

impl Sprite3D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Sprite3D";

    /// A sprite of the image at `texture`, with every other field at its
    /// default.
    pub fn new(texture: AssetPath) -> Self {
        Self {
            texture: Some(texture),
            ..Self::default()
        }
    }

    /// The same sprite, turned toward the camera as `billboard` says.
    pub fn with_billboard(mut self, billboard: Billboard3D) -> Self {
        self.billboard = billboard;
        self
    }

    /// The same sprite, with `alpha`.
    pub fn with_alpha(mut self, alpha: SpriteAlpha3D) -> Self {
        self.alpha = alpha;
        self
    }

    /// Whether it casts the sun's shadow: asked to, and masked.
    pub fn casts_shadows(&self) -> bool {
        self.cast_shadows && matches!(self.alpha, SpriteAlpha3D::Mask(_))
    }

    /// The image it shows whole and what its surface reads it as, for its
    /// smaller levels; `None` for one with an atlas, which shows a frame: a
    /// level of the sheet would mix in the frames beside it, so it is drawn
    /// from the sheet itself.
    pub fn whole_image(&self) -> Option<(&AssetPath, TextureUse)> {
        let path = self.texture.as_ref().filter(|_| self.atlas.is_none())?;
        let whole = (Vec2::ZERO, Vec2::ONE);
        let surface = SpriteSurface3D::new(None, whole, self.alpha, self.shaded, self.double_sided);
        Some((path, surface.standard().base_color_use()))
    }

    /// What can be drawn of `pixel_size`: a positive, finite size, or
    /// `None` — said by the caller once — for one that draws nothing.
    pub fn usable_pixel_size(&self) -> Option<f32> {
        (self.pixel_size.is_finite() && self.pixel_size > 0.0).then_some(self.pixel_size)
    }
}

/// Loads every sprite's texture and atlas into the stores, so the frame's
/// draw list finds them by path — a spawned sprite, a path edited, a frame
/// changed — a whole image with the smaller levels its surface reads. A render texture is made as any texture is (stage 84); a
/// camera drawing into it leaves the sprite out.
pub fn resolve_world(
    world: &fanalor_ecs::World,
    textures: &mut fanalor_assets::Textures,
    atlases: Option<&mut fanalor_assets::Atlases>,
    device: &fanalor_render::wgpu::Device,
    queue: &fanalor_render::wgpu::Queue,
) {
    let mut atlases = atlases;
    for (_, sprite) in world.query::<Sprite3D>() {
        if let Some((path, read_as)) = sprite.whole_image() {
            if !textures.is_ready_for(path, read_as) {
                textures.load_for(device, queue, path, &[read_as]);
            }
        } else if let Some(path) = &sprite.texture {
            if textures.by_path_handle(path).is_none() {
                textures.load(device, queue, path);
            }
        }
        let (Some(path), Some(store)) = (&sprite.atlas, atlases.as_deref_mut()) else {
            continue;
        };
        let handle = store.load(path);
        if sprite.texture.is_none() {
            if let Some(sheet) = store.try_get(handle).and_then(|a| a.texture().cloned()) {
                if textures.by_path_handle(&sheet).is_none() {
                    textures.load(device, queue, &sheet);
                }
            }
        }
    }
}
