//! The window: how it opens ([`WindowConfig`]), and what a game may change
//! of it while it runs ([`GameWindow`], `tick.window`) — its size, its
//! fullscreen, the cursor — kept separate from the event loop that consumes
//! both.

pub mod cursor;
pub mod display;
#[cfg(test)]
pub(crate) mod fake;
pub mod game_window;
pub(crate) mod seam;

pub use cursor::CursorGrab;
pub use display::{Fullscreen, Monitor, VideoMode};
pub use game_window::GameWindow;
pub use seam::Abilities;

use winit::window::WindowAttributes;

/// How the window opens.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// made from `Default` (or its constructor) and changed field by field or
/// through its `with_…` setters where it has them; a struct literal does not
/// compile (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_core::WindowConfig as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         title: s.title,
///         width: s.width,
///         height: s.height,
///     }
/// }
/// ```
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct WindowConfig {
    /// The window title; also names the game's default save directory.
    pub title: String,
    /// Inner width in logical pixels.
    pub width: u32,
    /// Inner height in logical pixels.
    pub height: u32,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "Fanalor Engine".into(),
            width: 1280,
            height: 720,
        }
    }
}

impl WindowConfig {
    /// A window titled `title`, at the default size (1280 × 720).
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// This, with [`title`](Self::title) set.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// This, [`width`](Self::width) × [`height`](Self::height) logical
    /// pixels.
    pub fn with_size(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// A desktop window of `width` × `height` logical pixels.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn to_attributes(&self) -> WindowAttributes {
        winit::window::Window::default_attributes()
            .with_title(self.title.clone())
            .with_inner_size(winit::dpi::LogicalSize::new(self.width, self.height))
    }

    /// A canvas appended to the page, sized by the page.
    ///
    /// The size is left out on purpose: winit writes a requested size into
    /// the canvas's style, which would pin it against the page's CSS. The
    /// page lays the canvas out, winit's resize observer reports the size it
    /// got, and the frame follows — the window size a manifest names is a
    /// desktop setting. The title is the page's, since a canvas has none.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn to_attributes(&self) -> WindowAttributes {
        use winit::platform::web::WindowAttributesExtWebSys;

        winit::window::Window::default_attributes()
            .with_title(self.title.clone())
            .with_append(true)
    }
}
