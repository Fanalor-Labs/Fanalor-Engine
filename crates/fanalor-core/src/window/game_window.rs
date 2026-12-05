//! The window as a game's tick sees it: what it is now, and the changes the
//! game asked for, carried out by the loop between frames.
//!
//! Requests, like a scene change, and for the same reason: the tick runs
//! inside the frame, and a window that went fullscreen under it would
//! resize the surface the frame is being drawn into. Godot's
//! `DisplayServer.window_set_mode` and Unity's `Screen.SetResolution` are
//! deferred to the end of the frame the same way.

use super::cursor::{CursorGrab, GameCursor};
use super::display::{Fullscreen, Monitor, VideoMode};
use super::seam::{Abilities, Shown, WindowSeam};

/// The changes asked for this frame. The last of each kind wins.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Pending {
    fullscreen: Option<Fullscreen>,
    size: Option<(u32, u32)>,
    vsync: Option<bool>,
}

/// A game's window: how it fills the screen, its size, vsync, the
/// monitors' modes and the cursor — read now, changed from the next frame
/// on.
///
/// `tick.window`. What is read is the window as the loop last saw it; what
/// is set waits for the end of the frame. In the editor the window requests
/// are dropped — the editor's window is not the game's to resize, as Unity's
/// `Screen.SetResolution` does nothing in its editor — and the cursor is the
/// game's only while the person has clicked it into the game view; headless
/// they are granted at once, as a window that took them would.
#[derive(Debug, Clone, Default)]
pub struct GameWindow {
    shown: Shown,
    abilities: Abilities,
    monitors: Vec<Monitor>,
    pending: Pending,
    /// The windowed size last asked for, kept while fullscreen and applied
    /// when the window is windowed again.
    windowed_size: Option<(u32, u32)>,
    /// The cursor: grabbed or not, shown or not; see `window/cursor.rs`.
    cursor: GameCursor,
}

impl GameWindow {
    /// How the window fills the screen now.
    pub fn fullscreen(&self) -> Fullscreen {
        self.shown.fullscreen
    }

    /// The inner size now, in physical pixels.
    pub fn size(&self) -> (u32, u32) {
        self.shown.size
    }

    /// Whether frames wait for the display's refresh now.
    pub fn vsync(&self) -> bool {
        self.shown.vsync
    }

    /// What this platform lets a game change: no size and no vsync on the
    /// web, where the page lays the canvas out and the browser paces frames.
    pub fn abilities(&self) -> Abilities {
        self.abilities
    }

    /// Every monitor, the window's marked [`Monitor::current`]. Empty before
    /// the window exists, headless, and on the web.
    pub fn monitors(&self) -> &[Monitor] {
        &self.monitors
    }

    /// The monitor the window is on, else the first there is.
    pub fn monitor(&self) -> Option<&Monitor> {
        self.monitors
            .iter()
            .find(|monitor| monitor.current)
            .or_else(|| self.monitors.first())
    }

    /// The modes exclusive fullscreen can switch the window's monitor to.
    pub fn modes(&self) -> &[VideoMode] {
        self.monitor()
            .map_or(&[], |monitor| monitor.modes.as_slice())
    }

    /// The windowed size the window takes when it is next windowed: the last
    /// asked for, else its size now.
    pub fn windowed_size(&self) -> (u32, u32) {
        self.windowed_size.unwrap_or(self.shown.size)
    }

    /// Asks for `mode` from the next frame on. In a browser it takes effect
    /// only after a key, click or touch (the Fullscreen API needs a
    /// gesture, which a tick reacting to one has had); exclusive is
    /// borderless where there is no mode to switch to.
    pub fn set_fullscreen(&mut self, mode: Fullscreen) {
        self.pending.fullscreen = Some(mode);
    }

    /// Asks for a windowed inner size, in physical pixels. While fullscreen
    /// it is kept for when the window is windowed again. Nothing on the web;
    /// a size of zero is not a window and is refused.
    pub fn set_size(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            log::warn!("a {width} × {height} window was asked for; keeping the size it has");
            return;
        }
        self.pending.size = Some((width, height));
    }

    /// Asks for vsync on or off: the surface's present mode. Nothing on the
    /// web, where the browser paces frames.
    pub fn set_vsync(&mut self, on: bool) {
        self.pending.vsync = Some(on);
    }

    /// Asks for the cursor held to the window — [`CursorGrab::Locked`] for
    /// mouse look — or let go, from the next frame on. Kept while the window
    /// does not have the focus, which lets go of it, and asked for again
    /// when it does. In a browser the lock is asked for at the end of a
    /// frame with a key, click or touch (pointer lock needs the page's
    /// gesture) and the browser lets go of it on Escape —
    /// [`cursor_grab`](Self::cursor_grab) then reads `None` while this
    /// stays asked, and the next click locks again. In the editor it holds
    /// only once the game view is clicked, and Escape lets go.
    pub fn set_cursor_grab(&mut self, grab: CursorGrab) {
        self.cursor.set_grab(grab);
    }

    /// Asks for the cursor shown or hidden over the window, from the next
    /// frame on. Shown again while the window does not have the focus.
    pub fn set_cursor_visible(&mut self, visible: bool) {
        self.cursor.set_visible(visible);
    }

    /// How the cursor is held now: what was asked, or what the platform took
    /// in its place, and `None` while the window does not have the focus or
    /// after a browser let go of the lock.
    pub fn cursor_grab(&self) -> CursorGrab {
        self.cursor.grab()
    }

    /// The grab the game asks for, this frame's request included, whether
    /// or not the window has it now: a "click to play" prompt shows while
    /// `cursor_grab() == CursorGrab::None && cursor_grab_wanted() !=
    /// CursorGrab::None` — not while the two differ, since X11 holds a
    /// wanted `Locked` as `Confined`.
    pub fn cursor_grab_wanted(&self) -> CursorGrab {
        self.cursor.wanted_grab()
    }

    /// Whether the cursor is shown now.
    pub fn cursor_visible(&self) -> bool {
        self.cursor.visible()
    }

    /// Whether the game asks for the cursor shown, this frame's request
    /// included.
    pub fn cursor_visible_wanted(&self) -> bool {
        self.cursor.wanted_visible()
    }

    /// Whether a change waits for the end of the frame.
    pub fn is_pending(&self) -> bool {
        self.pending != Pending::default() || self.cursor.is_pending()
    }

    /// Whether the game wants the cursor — held, or hidden — this frame's
    /// request included: what the editor's game view hands over on a click.
    pub(crate) fn wants_cursor(&self) -> bool {
        self.cursor.wanted_grab() != CursorGrab::None || !self.cursor.wanted_visible()
    }

    /// Another game runs, or none: the one before asked for the cursor, not
    /// this one. Let go of at the end of the frame, as any change is.
    pub(crate) fn forget_cursor(&mut self) {
        self.cursor.forget();
    }

    /// The editor's game view holds the cursor this frame.
    pub(crate) fn capture_cursor(&mut self) {
        self.cursor.capture();
    }

    /// Whether the editor's game view held the cursor last frame: whether
    /// the mouse's raw motion is the game's.
    pub(crate) fn cursor_captured(&self) -> bool {
        self.cursor.captured()
    }

    /// The window gained or lost the focus; the cursor follows at once.
    pub(crate) fn on_focus(&mut self, focused: bool, editor: bool, seam: &mut dyn WindowSeam) {
        self.cursor.on_focus(focused, editor, seam);
    }

    /// Carries out the cursor's requests, in the editor too, where the
    /// window's are dropped. `gesture`: the frame saw a key, click or touch.
    pub(crate) fn apply_cursor(&mut self, editor: bool, gesture: bool, seam: &mut dyn WindowSeam) {
        self.cursor.apply(editor, gesture, seam);
    }

    /// Drops what was asked: the editor's way of keeping its window.
    pub(crate) fn drop_requests(&mut self) {
        if self.pending != Pending::default() {
            log::info!("the editor keeps its own window; the game's window requests are dropped");
        }
        self.pending = Pending::default();
    }

    /// Reads how the window is shown — fullscreen, size, vsync — without
    /// the monitors: once a frame, since a platform can change it with no
    /// event to say so (a browser granting fullscreen to a canvas already
    /// the size of the page; Escape leaving it).
    pub(crate) fn refresh_shown(&mut self, seam: &dyn WindowSeam) {
        self.shown = seam.shown();
        self.cursor.refresh_shown(seam);
    }

    /// Reads the window afresh: after it was made, moved or resized.
    pub(crate) fn refresh(&mut self, seam: &dyn WindowSeam) {
        self.abilities = seam.abilities();
        self.shown = seam.shown();
        self.monitors = seam.monitors();
    }

    /// Carries out what was asked, then reads the window back. Fullscreen
    /// first, so a windowed size is asked of a window that is windowed.
    pub(crate) fn apply(&mut self, seam: &mut dyn WindowSeam) {
        let pending = std::mem::take(&mut self.pending);
        if pending == Pending::default() {
            return;
        }
        let abilities = seam.abilities();
        if let Some(size) = pending.size {
            if abilities.resize {
                self.windowed_size = Some(size);
            } else {
                log::info!("the page lays the canvas out; a window size is not the game's to set");
            }
        }
        let target = pending.fullscreen.unwrap_or(self.shown.fullscreen);
        if let Some(mode) = pending.fullscreen {
            let granted = seam.set_fullscreen(mode);
            if granted != mode {
                log::warn!("{mode:?} is not available here; asked for {granted:?} instead");
            }
        }
        // A size waits for a window: asked for now if the window is (or is
        // becoming) windowed, else kept for when it is.
        let leaving = pending.fullscreen == Some(Fullscreen::Windowed);
        if abilities.resize && target == Fullscreen::Windowed && (pending.size.is_some() || leaving)
        {
            if let Some((width, height)) = self.windowed_size {
                seam.set_size(width, height);
            }
        }
        if let Some(on) = pending.vsync {
            if abilities.vsync {
                seam.set_vsync(on);
            } else {
                log::info!("the browser paces frames; vsync stays on");
            }
        }
        self.refresh(seam);
    }
}

#[cfg(test)]
mod tests;
