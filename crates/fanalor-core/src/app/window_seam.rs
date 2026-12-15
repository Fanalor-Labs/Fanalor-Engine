//! The real window behind `tick.window`: winit's, and the renderer's
//! surface for vsync — carried out between frames.
//!
//! The one place the game's window requests meet the platform. Natively
//! winit does what is asked; exclusive fullscreen needs a mode of the
//! window's monitor that matches, else it is borderless. In a browser the
//! canvas goes fullscreen through the Fullscreen API — winit 0.30 calls
//! `requestFullscreen` straight away, which the browser grants only while
//! the page has transient activation from a key, click or touch; a tick
//! reacting to one is carried out within that window of a few seconds —
//! and the size and vsync are the page's and the browser's. The cursor is
//! held through winit's grab, which falls back from a lock to a confinement
//! where there is no lock (X11); on the web the lock is the canvas's
//! pointer lock, read back from the page every frame because the browser
//! lets go of it on its own.

use fanalor_render::Renderer;
use winit::window::Window;

use super::App;
use crate::window::seam::{Abilities, Shown, WindowSeam};
use crate::window::{CursorGrab, Fullscreen, GameWindow, Monitor, VideoMode};

/// The window and the renderer drawing into it, borrowed for one call.
pub(super) struct WinitWindow<'a> {
    pub(super) window: &'a Window,
    pub(super) renderer: Option<&'a mut Renderer>,
}

impl WindowSeam for WinitWindow<'_> {
    fn abilities(&self) -> Abilities {
        let native = !cfg!(target_arch = "wasm32");
        Abilities {
            resize: native,
            vsync: native && self.renderer.is_some(),
            lock_needs_gesture: !native,
        }
    }

    fn shown(&self) -> Shown {
        let size = self.window.inner_size();
        let fullscreen = match self.window.fullscreen() {
            None => Fullscreen::Windowed,
            Some(winit::window::Fullscreen::Borderless(_)) => Fullscreen::Borderless,
            Some(winit::window::Fullscreen::Exclusive(mode)) => {
                Fullscreen::Exclusive(video_mode(&mode))
            }
        };
        Shown {
            fullscreen,
            size: (size.width, size.height),
            vsync: self.renderer.as_ref().is_none_or(|r| r.vsync()),
        }
    }

    fn monitors(&self) -> Vec<Monitor> {
        // A page has no monitors to list (winit's web backend asks the
        // browser for a permission to), and no modes to switch to.
        if cfg!(target_arch = "wasm32") {
            return Vec::new();
        }
        let current = self.window.current_monitor();
        self.window
            .available_monitors()
            .map(|monitor| {
                let size = monitor.size();
                Monitor {
                    name: monitor.name(),
                    width: size.width,
                    height: size.height,
                    modes: monitor.video_modes().map(|m| video_mode(&m)).collect(),
                    current: current.as_ref() == Some(&monitor),
                }
            })
            .collect()
    }

    fn set_fullscreen(&mut self, mode: Fullscreen) -> Fullscreen {
        use winit::window::Fullscreen as Winit;
        let (asked, granted) = match mode {
            Fullscreen::Windowed => (None, mode),
            Fullscreen::Borderless => (Some(Winit::Borderless(None)), mode),
            Fullscreen::Exclusive(wanted) => match self.find_mode(wanted) {
                Some(handle) => (Some(Winit::Exclusive(handle)), mode),
                None => (Some(Winit::Borderless(None)), Fullscreen::Borderless),
            },
        };
        if asked.is_none() && self.page_is_windowed() {
            return granted;
        }
        self.window.set_fullscreen(asked);
        granted
    }

    fn set_size(&mut self, width: u32, height: u32) {
        // `None` is "asked, the resize event will say": nothing to do now.
        let _ = self
            .window
            .request_inner_size(winit::dpi::PhysicalSize::new(width, height));
    }

    fn set_vsync(&mut self, on: bool) {
        if let Some(renderer) = self.renderer.as_deref_mut() {
            renderer.set_vsync(on);
        }
    }

    fn set_cursor_grab(&mut self, grab: CursorGrab) -> CursorGrab {
        use winit::window::CursorGrabMode as Mode;
        let took = |mode| match self.window.set_cursor_grab(mode) {
            Ok(()) => true,
            Err(winit::error::ExternalError::NotSupported(_)) => false,
            Err(error) => {
                log::warn!("the cursor could not be held {mode:?}: {error}");
                false
            }
        };
        match grab {
            CursorGrab::None => {
                took(Mode::None);
                CursorGrab::None
            }
            CursorGrab::Locked if took(Mode::Locked) => CursorGrab::Locked,
            CursorGrab::Locked | CursorGrab::Confined if took(Mode::Confined) => {
                CursorGrab::Confined
            }
            CursorGrab::Locked | CursorGrab::Confined => CursorGrab::None,
        }
    }

    fn set_cursor_visible(&mut self, visible: bool) {
        self.window.set_cursor_visible(visible);
    }

    #[cfg(target_arch = "wasm32")]
    fn cursor_grab_shown(&self) -> Option<CursorGrab> {
        use winit::platform::web::WindowExtWebSys;
        let canvas = self.window.canvas()?;
        let locked = web_sys::window()
            .and_then(|page| page.document())
            .and_then(|document| document.pointer_lock_element())
            .is_some_and(|element| {
                let element: &wasm_bindgen::JsValue = element.as_ref();
                let canvas: &wasm_bindgen::JsValue = canvas.as_ref();
                element == canvas
            });
        Some(if locked {
            CursorGrab::Locked
        } else {
            CursorGrab::None
        })
    }
}

impl WinitWindow<'_> {
    /// Whether leaving fullscreen is nothing to do because the page is not
    /// fullscreen. winit's web backend leaves it by
    /// `document.exitFullscreen()` whatever the page is, and a browser
    /// rejects that promise when nothing is fullscreen — an uncaught error
    /// on the page, as a kept `Settings` applied at start asks for windowed
    /// (docs/api-notes/winit.md). The web only: natively winit's own
    /// `fullscreen()` can lag the window — on Wayland until the compositor
    /// configures it — so a windowed request always goes through there.
    #[cfg(target_arch = "wasm32")]
    fn page_is_windowed(&self) -> bool {
        self.window.fullscreen().is_none()
    }

    /// Natively a windowed request always goes through (see the web's).
    #[cfg(not(target_arch = "wasm32"))]
    fn page_is_windowed(&self) -> bool {
        false
    }

    /// The window's monitor's mode matching `wanted`, else any monitor's;
    /// an exact refresh rate first, the size alone after.
    fn find_mode(&self, wanted: VideoMode) -> Option<winit::monitor::VideoModeHandle> {
        let monitors = self
            .window
            .current_monitor()
            .into_iter()
            .chain(self.window.available_monitors());
        let modes: Vec<_> = monitors.flat_map(|m| m.video_modes()).collect();
        modes
            .iter()
            .find(|mode| video_mode(mode) == wanted)
            .or_else(|| {
                modes
                    .iter()
                    .filter(|mode| video_mode(mode).size() == wanted.size())
                    .max_by_key(|mode| mode.refresh_rate_millihertz())
            })
            .cloned()
    }
}

fn video_mode(mode: &winit::monitor::VideoModeHandle) -> VideoMode {
    let size = mode.size();
    VideoMode {
        width: size.width,
        height: size.height,
        refresh_millihertz: mode.refresh_rate_millihertz(),
        bit_depth: mode.bit_depth(),
    }
}

impl App {
    /// The game window as the platform has it: after the window is made,
    /// and after a resize, which is also how a browser says fullscreen was
    /// granted.
    pub(super) fn refresh_game_window(&mut self) {
        let Some(window) = self.window.clone() else {
            return;
        };
        let seam = WinitWindow {
            window: &window,
            renderer: self.renderer.as_mut(),
        };
        self.game_window.refresh(&seam);
    }

    /// How the window is shown, read before the frame's ticks: cheap — the
    /// window's own state — and the only way to see a change the platform
    /// made with no event for it.
    pub(super) fn refresh_game_window_shown(&mut self) {
        let Some(window) = self.window.clone() else {
            return;
        };
        let seam = WinitWindow {
            window: &window,
            renderer: self.renderer.as_mut(),
        };
        self.game_window.refresh_shown(&seam);
    }

    /// Carries out the window requests the frame's ticks made, on the real
    /// window. Between frames: after the present, before the next is asked
    /// for — and before the frame's input ends, which says whether it saw a
    /// gesture.
    pub(super) fn apply_game_window(&mut self) {
        let Some(window) = self.window.clone() else {
            return;
        };
        let mut seam = WinitWindow {
            window: &window,
            renderer: self.renderer.as_mut(),
        };
        let gesture = self.input.saw_gesture();
        carry_out(&mut self.game_window, self.ui.is_some(), gesture, &mut seam);
    }

    /// What the frame's ticks asked of the window, done through `seam` —
    /// or, in the editor, whose window it is not, dropped, but for the
    /// cursor the game view was handed. Before the frame's input ends: a
    /// page locks the pointer only in a frame with a gesture.
    pub(super) fn carry_out_window_requests(&mut self, seam: &mut dyn WindowSeam) {
        let gesture = self.input.saw_gesture();
        carry_out(&mut self.game_window, self.ui.is_some(), gesture, seam);
    }
}

fn carry_out(game_window: &mut GameWindow, editor: bool, gesture: bool, seam: &mut dyn WindowSeam) {
    if editor {
        game_window.drop_requests();
    } else {
        game_window.apply(seam);
    }
    game_window.apply_cursor(editor, gesture, seam);
}

#[cfg(test)]
mod tests;
