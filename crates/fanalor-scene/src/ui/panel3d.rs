//! A UI panel standing in the 3D world: the UI under it laid out on the
//! panel rather than the screen, drawn into a texture of its own and shown
//! on a quad — Unreal's `WidgetComponent`, Godot's `SubViewport` on a quad.

use fanalor_render::glam::{UVec2, Vec2};

use crate::sprite3d::SpriteAlpha3D;

mod digest;
mod hit;

pub use digest::digest;
pub use hit::PanelHit;

/// A UI root in the 3D world: every [`UiRect`](super::UiRect) under its
/// entity is laid out on the panel — its points are the panel's pixels,
/// `size × pixels_per_metre` of them — drawn into a texture the engine
/// makes for it, and shown on a quad `size` metres across, centred on its
/// entity and facing its +Z, the UI's top-left at the quad's top-left as
/// seen from the front.
///
/// The HUD's scale and a small screen's shrink are the screen's: a panel
/// keeps its points whatever the window. Its texture is drawn again only
/// when what its UI draws changed, at most [`MAX_PIXELS`](Self::MAX_PIXELS)
/// a side. Drawn as a [`Sprite3D`](crate::Sprite3D) is — through a
/// generated surface, sorted, lit or unlit, picked in the editor by its
/// quad.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UiPanel3D {
    /// Width and height in metres, before its entity's scale; 1 × 0.5,
    /// the default, is not written.
    #[serde(default = "default_size", skip_serializing_if = "is_default_size")]
    pub size: Vec2,
    /// How many of the panel's pixels — its UI's points — a metre holds;
    /// 400, the default, is not written.
    #[serde(
        default = "default_pixels_per_metre",
        skip_serializing_if = "is_default_pixels_per_metre"
    )]
    pub pixels_per_metre: f32,
    /// Both faces drawn, the back mirrored; one-sided, the default, shows
    /// only the face its +Z looks out of.
    #[serde(default, skip_serializing_if = "is_no")]
    pub double_sided: bool,
    /// Drawn in its own colours, the default; lit by the scene's lights
    /// when off.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub unlit: bool,
    /// Blended over what is behind, the default — antialiased text — or
    /// cut out at a mask's cutoff.
    #[serde(default = "blend", skip_serializing_if = "is_blend")]
    pub alpha: SpriteAlpha3D,
    /// Pressed through the pointers' rays, the default: its controls are
    /// hovered, clicked, dragged and typed in, and its drawn elements stop
    /// a pointer from reaching what is behind (stage 179b). Off, a sign:
    /// every pointer passes through it.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub interactive: bool,
}

/// How a panel's texture is drawn: its UI's points, the texture's pixels,
/// and how many pixels a point is.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it
/// is made by [`UiPanel3D::picture`] and read field by field; a struct
/// literal does not compile (stage 173b,
/// docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_scene::ui::PanelPicture as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         points: s.points,
///         pixels: s.pixels,
///         scale: s.scale,
///         shrunk_from: s.shrunk_from,
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct PanelPicture {
    /// The panel's size in its UI's points: what its rects lay out on.
    pub points: Vec2,
    /// The texture drawn: the points, scaled down to at most
    /// [`UiPanel3D::MAX_PIXELS`] a side.
    pub pixels: UVec2,
    /// Pixels a point: 1 unless the panel asked for more than the texture
    /// holds.
    pub scale: f32,
    /// The pixels asked, when they were more than
    /// [`UiPanel3D::MAX_PIXELS`] a side and the texture was made smaller.
    pub shrunk_from: Option<UVec2>,
}

impl Default for UiPanel3D {
    fn default() -> Self {
        Self {
            size: default_size(),
            pixels_per_metre: default_pixels_per_metre(),
            double_sided: false,
            unlit: true,
            alpha: SpriteAlpha3D::Blend,
            interactive: true,
        }
    }
}

impl UiPanel3D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "UiPanel3D";

    /// The largest side of a panel's texture, in pixels: WebGL2's floor
    /// for a texture's side, so a panel draws the same in every browser.
    pub const MAX_PIXELS: u32 = 2048;

    /// A panel `size` metres across, with every other field at its default.
    pub fn new(size: Vec2) -> Self {
        Self {
            size,
            ..Self::default()
        }
    }

    /// The same panel, `pixels_per_metre` pixels a metre.
    pub fn with_pixels_per_metre(mut self, pixels_per_metre: f32) -> Self {
        self.pixels_per_metre = pixels_per_metre;
        self
    }

    /// The same panel, drawn on both faces or one.
    pub fn with_double_sided(mut self, double_sided: bool) -> Self {
        self.double_sided = double_sided;
        self
    }

    /// The same panel, unlit or lit.
    pub fn with_unlit(mut self, unlit: bool) -> Self {
        self.unlit = unlit;
        self
    }

    /// The same panel, pressed through the pointers or not.
    pub fn with_interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// The same panel, with `alpha`.
    pub fn with_alpha(mut self, alpha: SpriteAlpha3D) -> Self {
        self.alpha = alpha;
        self
    }

    /// Whether its quad casts the shadowed sun's shadow: when masked, as a
    /// [`Sprite3D`](crate::Sprite3D)'s does; a blended panel casts none.
    pub fn casts_shadows(&self) -> bool {
        matches!(self.alpha, SpriteAlpha3D::Mask(_))
    }

    /// How its texture is drawn, or `None` for a size or a pixel density
    /// that is not a positive, finite number — or that rounds to no pixel
    /// — which draws nothing; the caller says so.
    pub fn picture(&self) -> Option<PanelPicture> {
        let positive = |v: f32| v.is_finite() && v > 0.0;
        if !positive(self.size.x) || !positive(self.size.y) || !positive(self.pixels_per_metre) {
            return None;
        }
        let points = self.size * self.pixels_per_metre;
        if !points.is_finite() || points.x.round() < 1.0 || points.y.round() < 1.0 {
            return None;
        }
        let asked = points.round();
        let largest = asked.max_element();
        let max = Self::MAX_PIXELS as f32;
        if largest <= max {
            return Some(PanelPicture {
                points,
                pixels: asked.as_uvec2(),
                scale: asked.x / points.x,
                shrunk_from: None,
            });
        }
        // Shrunk as a whole, so the UI keeps its proportions and is only
        // drawn at a lower resolution.
        let shrink = max / largest;
        let pixels = (asked * shrink)
            .round()
            .max(Vec2::ONE)
            .min(Vec2::splat(max));
        Some(PanelPicture {
            points,
            pixels: pixels.as_uvec2(),
            scale: pixels.x / points.x,
            shrunk_from: Some(UVec2::new(
                asked.x.min(u32::MAX as f32) as u32,
                asked.y.min(u32::MAX as f32) as u32,
            )),
        })
    }
}

fn default_size() -> Vec2 {
    Vec2::new(1.0, 0.5)
}

fn is_default_size(size: &Vec2) -> bool {
    *size == default_size()
}

fn default_pixels_per_metre() -> f32 {
    400.0
}

fn is_default_pixels_per_metre(value: &f32) -> bool {
    *value == default_pixels_per_metre()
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

fn blend() -> SpriteAlpha3D {
    SpriteAlpha3D::Blend
}

fn is_blend(alpha: &SpriteAlpha3D) -> bool {
    *alpha == SpriteAlpha3D::Blend
}

#[cfg(test)]
mod tests;
