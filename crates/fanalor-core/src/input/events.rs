//! winit's window events folded into [`Input`]: a thin shell over the
//! backend-agnostic mutators, which is what keeps everything else testable
//! without a window.

use fanalor_render::glam::Vec2;
use winit::event::{DeviceEvent, ElementState, Ime, MouseScrollDelta, WindowEvent};
use winit::keyboard::PhysicalKey;

use super::{Input, TouchPhase};

impl Input {
    /// Folds one winit event into the state. Unhandled events are ignored.
    pub fn process_window_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let pressed = event.state == ElementState::Pressed;
                    self.on_key(code, pressed, event.repeat);
                    self.typing.on_key(code, pressed, event.text.as_deref());
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                let state = modifiers.state();
                self.typing.on_modifiers(
                    state.shift_key(),
                    state.control_key(),
                    state.alt_key(),
                    state.super_key(),
                );
            }
            WindowEvent::Ime(ime) => match ime {
                Ime::Preedit(text, cursor) => self.typing.on_preedit(text, *cursor),
                Ime::Commit(text) => self.typing.on_commit(text),
                Ime::Disabled => self.typing.on_ime_disabled(),
                Ime::Enabled => {}
            },
            WindowEvent::MouseInput { state, button, .. } => {
                self.on_mouse_button(*button, *state == ElementState::Pressed);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.on_cursor_moved(Vec2::new(position.x as f32, position.y as f32));
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    // Pixel deltas come from trackpads and are far larger per
                    // event; scale them into roughly line-sized units.
                    MouseScrollDelta::PixelDelta(pos) => pos.y as f32 / 120.0,
                };
                self.on_scroll(lines);
            }
            WindowEvent::Touch(touch) => {
                let phase = match touch.phase {
                    winit::event::TouchPhase::Started => TouchPhase::Started,
                    winit::event::TouchPhase::Moved => TouchPhase::Moved,
                    winit::event::TouchPhase::Ended => TouchPhase::Ended,
                    winit::event::TouchPhase::Cancelled => TouchPhase::Cancelled,
                };
                let at = Vec2::new(touch.location.x as f32, touch.location.y as f32);
                self.on_touch(touch.id, phase, at);
            }
            WindowEvent::Resized(size) => {
                self.set_screen(Vec2::new(size.width as f32, size.height as f32));
            }
            WindowEvent::Focused(false) => self.on_focus_lost(),
            WindowEvent::Focused(true) => self.on_focus_gained(),
            _ => {}
        }
    }

    /// Folds one winit device event into the state: the mouse's raw motion.
    /// The rest — raw keys and buttons, which the window's events already
    /// report — is ignored.
    pub fn process_device_event(&mut self, event: &DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (x, y) } = event {
            self.on_mouse_motion(Vec2::new(*x as f32, *y as f32));
        }
    }
}
