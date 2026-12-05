//! The cursor as a game asks for it — held to the window and shown or
//! hidden — and as the window has it: released while the window does not
//! have the focus, asked for again when it does, never held in the editor
//! unless the person handed it to the game.
//!
//! Requests, like the window's other changes: kept until the frame is over
//! and carried out between frames by the loop, which owns the window.
//! Godot's `Input.mouse_mode`, Unity's `Cursor.lockState` and
//! `Cursor.visible`, Bevy's `CursorOptions` are the same two settings.

use super::seam::WindowSeam;

/// How the cursor is held to the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CursorGrab {
    /// Free to leave the window.
    #[default]
    None,
    /// Held where it is, so only the mouse's raw motion
    /// ([`Input::mouse_motion`](crate::Input::mouse_motion)) moves: mouse
    /// look. On the web it is the canvas's pointer lock. X11 has no lock and
    /// confines the cursor instead (with a warning, once).
    Locked,
    /// Kept inside the window, still moving: a strategy game's edge scroll.
    /// macOS and the web have no confinement; the cursor stays free there,
    /// with a warning, once.
    Confined,
}

/// The two settings together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Settings {
    grab: CursorGrab,
    visible: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            grab: CursorGrab::None,
            visible: true,
        }
    }
}

/// The game's cursor: what it asked for, and what the window has.
#[derive(Debug, Clone, Default)]
pub(crate) struct GameCursor {
    /// What the game asked for, kept through a lost focus or a page that
    /// let go of the lock.
    wanted: Settings,
    /// Asked for this frame, carried out when it is over.
    pending_grab: Option<CursorGrab>,
    pending_visible: Option<bool>,
    /// What the window has, as far as the loop knows: what it was last told
    /// and granted, corrected by what a page says it has.
    applied: Settings,
    /// The grab last asked of the platform, which may have granted another
    /// (a lock confined): what is not asked again every frame.
    asked: CursorGrab,
    /// Set while the window does not have the focus.
    unfocused: bool,
    /// In the editor: whether the game view holds the cursor — asked for
    /// every frame it does, forgotten the first frame it is not.
    captured: bool,
    capture_asked: bool,
    /// The page's lock as last read: a page reading `None` after `Locked`
    /// let go of it — a request still on its way reads `None` after `None`.
    last_shown: Option<CursorGrab>,
    /// The page let go of the lock since the last frame's end: not asked
    /// for again at this one, whatever the frame saw. Escape is no gesture,
    /// but a click that blurred the page and took the lock with it is.
    let_go: bool,
    /// Fallbacks already warned about: asked, then granted.
    warned: Vec<(CursorGrab, CursorGrab)>,
}

impl GameCursor {
    /// Asks for `grab` from the end of the frame on.
    pub(crate) fn set_grab(&mut self, grab: CursorGrab) {
        self.pending_grab = Some(grab);
    }

    /// Asks for the cursor shown or hidden from the end of the frame on.
    pub(crate) fn set_visible(&mut self, visible: bool) {
        self.pending_visible = Some(visible);
    }

    /// The grab the window has now.
    pub(crate) fn grab(&self) -> CursorGrab {
        self.applied.grab
    }

    /// Whether the window shows the cursor now. In the editor the game view
    /// hides it, and this stays `true`.
    pub(crate) fn visible(&self) -> bool {
        self.applied.visible
    }

    /// The grab the game asks for, this frame's request included.
    pub(crate) fn wanted_grab(&self) -> CursorGrab {
        self.pending_grab.unwrap_or(self.wanted.grab)
    }

    /// Whether the game asks for the cursor shown, this frame's request
    /// included.
    pub(crate) fn wanted_visible(&self) -> bool {
        self.pending_visible.unwrap_or(self.wanted.visible)
    }

    /// Whether a request waits for the end of the frame.
    pub(crate) fn is_pending(&self) -> bool {
        self.pending_grab.is_some() || self.pending_visible.is_some()
    }

    /// Forgets what the game asked for, kept or pending.
    pub(crate) fn forget(&mut self) {
        self.wanted = Settings::default();
        self.pending_grab = None;
        self.pending_visible = None;
    }

    /// The editor's game view holds the cursor this frame.
    pub(crate) fn capture(&mut self) {
        self.capture_asked = true;
    }

    /// Whether the editor's game view held the cursor last frame.
    pub(crate) fn captured(&self) -> bool {
        self.captured
    }

    /// Reads what a page says it has: a browser lets go of the lock on its
    /// own — Escape, or the page losing the focus — with no event winit
    /// passes on. Nothing natively, where the window has what it was told.
    pub(crate) fn refresh_shown(&mut self, seam: &dyn WindowSeam) {
        let Some(shown) = seam.cursor_grab_shown() else {
            return;
        };
        if shown != self.applied.grab {
            if self.last_shown == Some(CursorGrab::Locked) && shown == CursorGrab::None {
                log::info!(
                    "the page let go of the pointer lock; the next click or key asks for it again"
                );
                self.let_go = true;
            }
            // Asked for again if it is still wanted: a release on the next
            // frame's gesture, a request not granted yet on the next gesture
            // too (the page's answer may still come, and reads as granted).
            self.applied.grab = shown;
            self.asked = shown;
        }
        self.last_shown = Some(shown);
    }

    /// The window gained or lost the focus: released at once on losing it,
    /// asked for again on gaining it — straight away, or on the web at the
    /// end of the next frame with a gesture. In the editor the game view's
    /// hold goes with the focus: only a click hands the cursor over again.
    pub(crate) fn on_focus(&mut self, focused: bool, editor: bool, seam: &mut dyn WindowSeam) {
        self.unfocused = !focused;
        if editor && !focused {
            self.captured = false;
            self.capture_asked = false;
        }
        self.carry_out(editor, false, seam);
    }

    /// Carries out what was asked, between frames. `gesture`: the frame saw
    /// what a page needs before it locks ([`Input::saw_gesture`](crate::Input::saw_gesture)).
    pub(crate) fn apply(&mut self, editor: bool, gesture: bool, seam: &mut dyn WindowSeam) {
        if let Some(grab) = self.pending_grab.take() {
            self.wanted.grab = grab;
        }
        if let Some(visible) = self.pending_visible.take() {
            self.wanted.visible = visible;
        }
        if editor {
            self.captured = std::mem::take(&mut self.capture_asked);
        }
        let let_go = std::mem::take(&mut self.let_go);
        let gesture = gesture && !let_go;
        self.carry_out(editor, gesture, seam);
    }

    fn carry_out(&mut self, editor: bool, gesture: bool, seam: &mut dyn WindowSeam) {
        let held = !self.unfocused && (!editor || self.captured);
        let desired = if held {
            self.wanted
        } else {
            Settings::default()
        };
        // The editor's cursor is egui's, which sets it from the icon the
        // game view asks for; the window is only told about the grab.
        if !editor && desired.visible != self.applied.visible {
            seam.set_cursor_visible(desired.visible);
            self.applied.visible = desired.visible;
        }
        if desired.grab == self.asked {
            return;
        }
        let waits = desired.grab == CursorGrab::Locked && seam.abilities().lock_needs_gesture;
        if waits && !gesture {
            return;
        }
        let granted = seam.set_cursor_grab(desired.grab);
        if granted != desired.grab && !self.warned.contains(&(desired.grab, granted)) {
            self.warned.push((desired.grab, granted));
            log::warn!(
                "the cursor cannot be held {:?} here; it is {granted:?} instead",
                desired.grab
            );
        }
        self.asked = desired.grab;
        self.applied.grab = granted;
    }
}
