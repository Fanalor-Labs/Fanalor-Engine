//! The text component: a string drawn in the world with a font.

pub mod icons;
pub mod markup;
mod measure;
pub mod paragraph;
mod prepare;
pub mod shape;

pub use measure::{TextMeasure, TextSize};
pub use prepare::{prepare, prepare_panels, resolve_fonts, ui_px};

use fanalor_assets::{AssetPath, Font, Fonts, Handle};

/// Which end of each line sits on the entity's origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Align {
    /// Lines start at the origin and run right.
    #[default]
    Left,
    /// Each line is centred on the origin.
    Center,
    /// Lines end at the origin.
    Right,
}

impl Align {
    /// How far left of the origin a line of `width` starts, as a share of
    /// that width.
    pub fn share(self) -> f32 {
        match self {
            Self::Left => 0.0,
            Self::Center => 0.5,
            Self::Right => 1.0,
        }
    }
}

/// A string drawn in world space, through its entity's transform.
///
/// The origin is the first line's baseline at the aligned end, so a label
/// sits on integer coordinates the way a tile edge does; further lines run
/// downward. Drawn by the sprite pipeline, interleaved with sprites and
/// tilemap layers by [`sort_order`](Self::sort_order).
///
/// The colour's alpha fades the glyphs, as it does a
/// [`Sprite2D`](crate::Sprite2D).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Text {
    /// What is drawn. `\n` starts a new line.
    ///
    /// With a [`key`](Self::key), the current language's string for it,
    /// written here by the [`Locale`](crate::Locale) each frame.
    pub content: String,
    /// The string-table key the content comes from, if it is translated:
    /// Godot's auto-translate, Unity's localized string. `None` — the
    /// default, and not written — draws `content` as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Lines wider than this break between words, in entity units — points
    /// on the screen, where the rect's own width caps it too. `None` — the
    /// default, and not written — breaks only at `\n`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_width: Option<f32>,
    /// Baseline to baseline, as a share of the face's line height.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub line_spacing: f32,
    /// The face, by path relative to the asset root. `None` draws with
    /// [`DEFAULT_FONT`](fanalor_assets::DEFAULT_FONT).
    #[serde(default)]
    pub font: Option<AssetPath>,
    /// The face a `[b]` run is set in — the family's bold file. `None` —
    /// the default, and not written — thickens the regular face instead
    /// (faux bold), as does a `[b]` inside a `[font=…]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold_font: Option<AssetPath>,
    /// Whether the content's inline tags (`[b]`, `[color=#f00]`,
    /// `[size=24]`, `[font=…]`, `[icon=…]`; see
    /// [`markup`](crate::text::markup)) style it. On — the default, and not
    /// written; off shows the brackets as typed, as a text field does.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub rich: bool,
    /// The em height, in entity units: before the transform's scale, one
    /// line of capitals is a little under this tall.
    pub size: f32,
    /// The raster resolution, in pixels per em. Independent of `size` so a
    /// label meant to be zoomed into can be crisp without being large.
    pub pixels_per_em: u32,
    /// Multiplied with the glyphs' coverage, which is white.
    pub color: [f32; 4],
    #[serde(default)]
    /// Which end of each line sits on the origin.
    pub align: Align,
    /// Draw order among sprites and tilemap layers. See
    /// [`Sprite2D::sort_order`](crate::Sprite2D::sort_order).
    #[serde(default)]
    pub sort_order: i32,
    /// The named layer it draws on, before `sort_order` is consulted. See
    /// [`SortingLayers`](crate::sorting::SortingLayers).
    #[serde(
        default = "crate::sorting::default_layer",
        skip_serializing_if = "crate::sorting::is_default_layer"
    )]
    pub sorting_layer: String,
    /// The light layers its glyphs are on, as a sprite's
    /// [`light_layers`](crate::Sprite2D::light_layers) are. The first — the
    /// default, and not written — is what every light lights unless told
    /// otherwise.
    #[serde(
        default = "crate::light::default_light_layers",
        skip_serializing_if = "crate::light::is_default_light_layers"
    )]
    pub light_layers: u32,

    /// The handle `font` resolves to — or the default font's. Never
    /// serialised: it addresses a slot in this session's [`Fonts`].
    #[serde(skip)]
    pub font_handle: Option<Handle<Font>>,
    /// The images its `[icon=…]` tags name, resolved by
    /// [`icons::resolve_world`]. Never serialised.
    #[serde(skip)]
    pub icons: Vec<icons::TextIcon>,
}

fn yes() -> bool {
    true
}

fn is_yes(value: &bool) -> bool {
    *value
}

fn one() -> f32 {
    1.0
}

fn is_one(value: &f32) -> bool {
    *value == 1.0
}

impl Default for Text {
    fn default() -> Self {
        Self {
            content: "Text".to_owned(),
            key: None,
            max_width: None,
            line_spacing: 1.0,
            font: None,
            bold_font: None,
            rich: true,
            size: 1.0,
            pixels_per_em: Self::DEFAULT_PIXELS_PER_EM,
            color: [1.0, 1.0, 1.0, 1.0],
            align: Align::Left,
            sort_order: 0,
            sorting_layer: crate::sorting::default_layer(),
            light_layers: crate::light::default_light_layers(),
            font_handle: None,
            icons: Vec::new(),
        }
    }
}

impl Text {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Text";

    /// Raster pixels per em when nothing says otherwise: crisp at the sizes
    /// a label is usually seen at, and a few hundred glyphs per atlas.
    pub const DEFAULT_PIXELS_PER_EM: u32 = 48;

    /// The largest raster size accepted. Beyond it one glyph approaches the
    /// atlas's own limit.
    pub const MAX_PIXELS_PER_EM: u32 = 512;

    /// A text of `content` with every other field at its default.
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            ..Default::default()
        }
    }

    /// The raster size actually used: [`pixels_per_em`](Self::pixels_per_em)
    /// kept within `1..=MAX_PIXELS_PER_EM`, so a zero typed into the
    /// inspector cannot divide by it.
    pub fn px(&self) -> u32 {
        self.pixels_per_em.clamp(1, Self::MAX_PIXELS_PER_EM)
    }

    /// How far past its width a line may reach and still fit, in ems: less
    /// than one unit of a 1000-unit face, so no letter ever shows past the
    /// edge, and many times what floats lose between a text's measured width
    /// and the width a rect made of it comes back as. A share of the em, not
    /// of a pixel: a text breaks the same at every raster size.
    const SLACK: f32 = 1.0 / 1024.0;

    /// How its lines break at `px` raster pixels per em, wrapping at
    /// `width` entity units — its own [`max_width`](Self::max_width), or a
    /// narrower one a rect imposes. A line up to a 1024th of the text's em
    /// past `width` still fits, so that a rect as wide as the text was
    /// measured does not break it.
    pub fn wrap_at(&self, px: u32, width: Option<f32>) -> fanalor_assets::fonts::Wrap {
        let per_unit = if self.size.is_finite() && self.size > 0.0 {
            px as f32 / self.size
        } else {
            0.0
        };
        fanalor_assets::fonts::Wrap {
            // No room at all wraps nothing, and must stay none.
            max_width: width.map(|w| match w * per_unit {
                max if max > 0.0 => max + px as f32 * Self::SLACK,
                none => none,
            }),
            line_spacing: self.line_spacing,
        }
    }

    /// The width it wraps at in a rect `rect` points wide: a rect wraps its
    /// text at its own width when the text wraps at all.
    pub(crate) fn wrap_in(&self, rect: f32) -> Option<f32> {
        self.max_width.map(|width| width.min(rect))
    }

    /// Points the text at `path` (or the default font) and resolves it.
    pub fn set_font(&mut self, path: Option<AssetPath>, fonts: &mut Fonts) {
        self.font_handle = Some(match &path {
            Some(path) => fonts.load(path),
            None => fonts.default_font(),
        });
        self.font = path;
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod rich_tests;
