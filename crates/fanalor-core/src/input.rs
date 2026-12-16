//! Keyboard and mouse state.
//!
//! `winit` reports discrete press and release *events*; game code wants to ask
//! "is this key down right now?" and "was it pressed this frame?". This module
//! bridges the two.
//!
//! The winit decoding ([`Input::process_window_event`]) is deliberately a thin
//! shell over backend-agnostic mutators like [`Input::on_key`]. `winit`'s
//! `KeyEvent` carries a private platform-specific field and cannot be
//! constructed outside the crate, so a design that folded events directly
//! would be untestable. Splitting them also leaves room for a second input
//! source later.
//!
//! The mouse's raw motion is kept apart from the cursor's movement
//! (`input/motion.rs`), and a look action reads it as a rate — as it reads
//! a finger's drag (`input/drag.rs`).
//!
//! Named actions sit on top: an [`ActionMap`] says which controls drive
//! "jump", and [`Input::action`] answers for the action rather than the key.
//! The raw reads stay — an editor shortcut is a key, not an action.

pub mod action;
pub mod binding;
mod drag;
pub mod drive;
mod events;
mod label;
pub mod map;
mod motion;
pub mod pads;
pub mod player;
mod query;
mod raw;
pub mod rebinding;
pub mod touch;
pub mod typing;

use std::cell::RefCell;
use std::collections::HashSet;

pub use action::ActionState;
pub use binding::{Binding, Direction, PadAxis, PadButton, TouchDir, TouchZone};
pub use drive::{drivable_binding, drive_action, HeldActions};
pub use map::{Action, ActionMap, MapError};
pub use motion::MouseAxis;
pub use player::PLAYER_CONTROLS;
pub use rebinding::BindingKind;
pub use touch::{Touch, TouchPhase};

use action::ActionStates;

use fanalor_render::glam::Vec2;
use winit::keyboard::KeyCode;

pub use winit::event::MouseButton;

/// Where the cursor reads while it is on no point of the game's screen —
/// off the editor's game view, or in an editor showing no game view:
/// negative, so nothing on the screen is under it.
pub const CURSOR_OUTSIDE: Vec2 = Vec2::splat(-1.0);

/// Snapshot of input state for the current frame.
///
/// Call [`Input::end_frame`] once per frame **after** the frame is handled;
/// nothing else clears the per-frame sets.
#[derive(Debug, Default, Clone)]
pub struct Input {
    keys_held: HashSet<KeyCode>,
    keys_pressed: HashSet<KeyCode>,
    keys_released: HashSet<KeyCode>,

    buttons_held: HashSet<MouseButton>,
    buttons_pressed: HashSet<MouseButton>,
    buttons_released: HashSet<MouseButton>,

    cursor: Vec2,
    /// `None` until the cursor is first seen, so the initial jump from the
    /// origin is not reported as a delta.
    last_cursor: Option<Vec2>,
    mouse_delta: Vec2,
    scroll_delta: f32,
    /// The mouse's raw motion this frame, apart from the cursor's; see
    /// `input/motion.rs`.
    mouse_motion: Vec2,
    /// The frame's length in seconds, which turns the motion into a rate.
    frame_seconds: f32,

    /// Every gamepad, merged: one player, any pad.
    pads: pads::Pads,
    /// Set while the window does not have focus. Pad events still arrive
    /// then — `gilrs` is not tied to a window — and a game in the background
    /// must not be steered by them.
    unfocused: bool,
    /// The focus went this frame: what it let go of was taken away, not
    /// released.
    focus_lost: bool,

    /// Text, editing keys and IME composition, for a focused text field.
    typing: typing::Typing,

    /// Fingers on the screen.
    touches: touch::Touches,
    /// The game's screen in physical pixels, which touch zones are parts of.
    screen: Vec2,

    /// Every action's state, re-derived by [`Input::update_actions`].
    actions: ActionStates,
    /// Action names asked for that the map does not have, so each is warned
    /// about once rather than every frame it is read.
    unknown: RefCell<HashSet<String>>,
}

impl Input {
    /// An input with nothing held, no actions bound and a zero-sized screen.
    pub fn new() -> Self {
        Self::default()
    }

    // --- backend-agnostic mutators -----------------------------------------

    /// Folds a key transition into the state.
    ///
    /// `repeat` events are ignored for the "pressed this frame" set: holding a
    /// key must report a press exactly once.
    pub fn on_key(&mut self, code: KeyCode, pressed: bool, repeat: bool) {
        if pressed {
            if !repeat {
                self.keys_pressed.insert(code);
            }
            self.keys_held.insert(code);
        } else {
            self.keys_held.remove(&code);
            self.keys_released.insert(code);
        }
    }

    /// Folds a mouse button transition into the state.
    pub fn on_mouse_button(&mut self, button: MouseButton, pressed: bool) {
        if pressed {
            self.buttons_pressed.insert(button);
            self.buttons_held.insert(button);
        } else {
            self.buttons_held.remove(&button);
            self.buttons_released.insert(button);
        }
    }

    /// Records the cursor at `position`; the first one is not reported as movement.
    pub fn on_cursor_moved(&mut self, position: Vec2) {
        self.cursor = position;
        if let Some(last) = self.last_cursor {
            self.mouse_delta += position - last;
        }
        self.last_cursor = Some(position);
    }

    /// Puts the cursor at `position` without counting it as movement: the
    /// screen it is read on moved under a still cursor.
    pub fn place_cursor(&mut self, position: Vec2) {
        self.cursor = position;
        self.last_cursor = Some(position);
    }

    /// The cursor is on no point of the game's screen — off the editor's
    /// game view: it reads [`CURSOR_OUTSIDE`], and its way back on is not
    /// counted as movement.
    pub fn on_cursor_outside(&mut self) {
        self.cursor = CURSOR_OUTSIDE;
        self.last_cursor = None;
    }

    /// Adds `lines` of scroll to this frame's total.
    pub fn on_scroll(&mut self, lines: f32) {
        self.scroll_delta += lines;
    }

    /// A pad button went down or up. Pads are numbered by the backend and
    /// the number only tells pads apart. Ignored while unfocused.
    pub fn on_pad_button(&mut self, pad: u32, button: PadButton, pressed: bool) {
        if !self.unfocused {
            self.pads.on_button(pad, button, pressed);
        }
    }

    /// A pad button's analog travel changed — a trigger, `0` to `1`.
    pub fn on_pad_button_value(&mut self, pad: u32, button: PadButton, value: f32) {
        if !self.unfocused {
            self.pads.on_button_value(pad, button, value);
        }
    }

    /// A stick axis moved, `-1` to `+1`.
    pub fn on_pad_axis(&mut self, pad: u32, axis: PadAxis, value: f32) {
        if !self.unfocused {
            self.pads.on_axis(pad, axis, value);
        }
    }

    /// A pad went away: what it held is released.
    pub fn on_pad_disconnected(&mut self, pad: u32) {
        self.pads.release(Some(pad));
    }

    /// The window came back to the front; pad input counts again.
    pub fn on_focus_gained(&mut self) {
        self.unfocused = false;
    }

    /// Every pad's merged state, for a raw read.
    pub fn pads(&self) -> &pads::Pads {
        &self.pads
    }

    /// Drops every held key, button and pad control, and ignores pads
    /// until focus returns.
    ///
    /// Without this, alt-tabbing while holding a key leaves it stuck down
    /// forever: the release lands on whatever window took focus. winit only
    /// synthesises releases on X11 and Windows, so this is the portable fix.
    pub fn on_focus_lost(&mut self) {
        self.unfocused = true;
        self.focus_lost = true;
        self.pads.release(None);
        for code in self.keys_held.drain() {
            self.keys_released.insert(code);
        }
        for button in self.buttons_held.drain() {
            self.buttons_released.insert(button);
        }
        self.touches.release_all();
    }

    /// A finger went down, moved or lifted, at `position` in physical pixels.
    pub fn on_touch(&mut self, id: u64, phase: TouchPhase, position: Vec2) {
        if self.unfocused {
            return;
        }
        self.touches.on_touch(id, phase, position);
    }

    /// The fingers down this frame, and those that lifted in it.
    pub fn touches(&self) -> &[Touch] {
        self.touches.list()
    }

    /// The game's screen in physical pixels: what touch zones divide.
    /// A new size moves no finger: each one's next report places it on
    /// the new screen.
    pub fn set_screen(&mut self, size: Vec2) {
        let size = size.max(Vec2::ZERO);
        if size != self.screen {
            self.touches.on_resize();
        }
        self.screen = size;
    }

    /// The game's screen in physical pixels, as the loop last set it: the
    /// window's size, or in the editor the game view's while it plays.
    pub fn screen(&self) -> Vec2 {
        self.screen
    }

    /// What was typed this frame: text, editing keys, IME composition.
    pub fn typing(&self) -> &typing::Typing {
        &self.typing
    }

    /// The typing, to feed it without a window: a test, a second input
    /// source.
    pub fn typing_mut(&mut self) -> &mut typing::Typing {
        &mut self.typing
    }

    /// Clears the per-frame sets. Held state survives.
    pub fn end_frame(&mut self) {
        self.keys_pressed.clear();
        self.keys_released.clear();
        self.buttons_pressed.clear();
        self.buttons_released.clear();
        self.focus_lost = false;
        self.mouse_delta = Vec2::ZERO;
        self.scroll_delta = 0.0;
        self.mouse_motion = Vec2::ZERO;
        self.pads.end_frame();
        self.typing.end_frame();
        self.touches.end_frame();
    }
}

#[cfg(test)]
mod tests;
