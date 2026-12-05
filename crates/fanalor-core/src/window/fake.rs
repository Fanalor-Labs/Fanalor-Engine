//! A window that is not there, for tests: it does what it is asked, as a
//! desktop would, and writes down every call.

use super::cursor::CursorGrab;
use super::display::{Fullscreen, Monitor, VideoMode};
use super::seam::{Abilities, Shown, WindowSeam};

/// One call the loop made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Call {
    Fullscreen(Fullscreen),
    Size(u32, u32),
    Vsync(bool),
    /// What the platform granted.
    CursorGrab(CursorGrab),
    CursorVisible(bool),
}

/// A desktop with one 1920 × 1080 monitor that also does 1280 × 720 —
/// or, with [`FakeWindow::browser`], a page.
#[derive(Debug, Clone)]
pub(crate) struct FakeWindow {
    pub(crate) shown: Shown,
    pub(crate) abilities: Abilities,
    pub(crate) monitors: Vec<Monitor>,
    pub(crate) calls: Vec<Call>,
    /// Whether it can lock the cursor (X11 cannot) and confine it (macOS
    /// and a page cannot).
    pub(crate) can_lock: bool,
    pub(crate) can_confine: bool,
    /// A page's pointer lock, which the browser reports and may let go of:
    /// `None` on a desktop, which has what it was told.
    pub(crate) page_lock: Option<CursorGrab>,
}

pub(crate) const FULL_HD: VideoMode = VideoMode {
    width: 1920,
    height: 1080,
    refresh_millihertz: 60_000,
    bit_depth: 32,
};

pub(crate) const HD: VideoMode = VideoMode {
    width: 1280,
    height: 720,
    refresh_millihertz: 60_000,
    bit_depth: 32,
};

impl FakeWindow {
    pub(crate) fn desktop() -> Self {
        Self {
            shown: Shown {
                fullscreen: Fullscreen::Windowed,
                size: (1280, 720),
                vsync: true,
            },
            abilities: Abilities::default(),
            monitors: vec![Monitor {
                name: Some("fake".to_owned()),
                width: 1920,
                height: 1080,
                modes: vec![FULL_HD, HD],
                current: true,
            }],
            calls: Vec::new(),
            can_lock: true,
            can_confine: true,
            page_lock: None,
        }
    }

    /// A desktop that cannot lock the cursor, as X11.
    pub(crate) fn x11() -> Self {
        Self {
            can_lock: false,
            ..Self::desktop()
        }
    }

    /// No size to set, vsync fixed, no modes, a lock only with a gesture and
    /// no confinement: what a page allows. Its lock is granted at once.
    pub(crate) fn browser() -> Self {
        let mut page = Self::desktop();
        page.abilities = Abilities {
            resize: false,
            vsync: false,
            lock_needs_gesture: true,
        };
        page.monitors.clear();
        page.can_confine = false;
        page.page_lock = Some(CursorGrab::None);
        page
    }
}

impl WindowSeam for FakeWindow {
    fn abilities(&self) -> Abilities {
        self.abilities
    }

    fn shown(&self) -> Shown {
        self.shown
    }

    fn monitors(&self) -> Vec<Monitor> {
        self.monitors.clone()
    }

    fn set_fullscreen(&mut self, mode: Fullscreen) -> Fullscreen {
        let has_mode = |wanted: &VideoMode| {
            self.monitors
                .iter()
                .any(|monitor| monitor.modes.contains(wanted))
        };
        let granted = match mode {
            Fullscreen::Exclusive(wanted) if !has_mode(&wanted) => Fullscreen::Borderless,
            other => other,
        };
        self.calls.push(Call::Fullscreen(granted));
        self.shown.fullscreen = granted;
        self.shown.size = match granted {
            Fullscreen::Windowed => self.shown.size,
            Fullscreen::Borderless => (1920, 1080),
            Fullscreen::Exclusive(mode) => mode.size(),
        };
        granted
    }

    fn set_size(&mut self, width: u32, height: u32) {
        self.calls.push(Call::Size(width, height));
        self.shown.size = (width, height);
    }

    fn set_vsync(&mut self, on: bool) {
        self.calls.push(Call::Vsync(on));
        self.shown.vsync = on;
    }

    fn set_cursor_grab(&mut self, grab: CursorGrab) -> CursorGrab {
        let granted = match grab {
            CursorGrab::Locked if !self.can_lock && self.can_confine => CursorGrab::Confined,
            CursorGrab::Locked if !self.can_lock => CursorGrab::None,
            CursorGrab::Confined if !self.can_confine => CursorGrab::None,
            other => other,
        };
        self.calls.push(Call::CursorGrab(granted));
        if self.page_lock.is_some() {
            self.page_lock = Some(granted);
        }
        granted
    }

    fn set_cursor_visible(&mut self, visible: bool) {
        self.calls.push(Call::CursorVisible(visible));
    }

    fn cursor_grab_shown(&self) -> Option<CursorGrab> {
        self.page_lock
    }
}
