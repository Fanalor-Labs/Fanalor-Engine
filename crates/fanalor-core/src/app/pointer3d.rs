//! The mouse and the fingers pointed into the 3D world: each frame, before
//! the tick, every pointer the HUD and the touch zones leave free casts a
//! ray through the 3D camera drawn under it, and what it meets tells the
//! [`Pickable`]s it is over, pressed and clicked
//! (docs/decisions/178-a-click-in-the-world-is-a-ray-through-the-colliders.md).
//!
//! Colliders, not the drawn mesh nor a GPU pass — Godot's
//! `input_ray_pickable`, Unity's `PhysicsRaycaster`, Unreal's click events
//! by a trace: it works headless, reads back nothing a frame late, and is
//! the ray a game already casts with `query3d::ray`.
//!
//! [`Pickable`]: fanalor_scene::Pickable

mod event;
mod pointers;
mod sample;
#[cfg(test)]
mod tests;

pub use event::{PointerEvent3D, PointerEventKind, PointerId};
pub use pointers::Pointer3D;
pub(crate) use sample::Sample;

use fanalor_render::glam::Vec2;
use fanalor_scene::UiLayout;
use winit::event::MouseButton;

use super::ui_input::Run;
use super::App;
use sample::Lenses;

/// The mouse buttons a pointer event names.
const BUTTONS: [MouseButton; 5] = [
    MouseButton::Left,
    MouseButton::Right,
    MouseButton::Middle,
    MouseButton::Back,
    MouseButton::Forward,
];

impl App {
    /// The frame's pointers, before the HUD's controls update — each with
    /// its ray, and whether the HUD has it as the press found the HUD: an
    /// open list a click off closes, a typed-in field a click off ends,
    /// take that click, which is no world's (`app/update.rs` orders it).
    /// None while the simulation is off.
    pub(super) fn sample_pointers_3d(&mut self) {
        self.pointer_samples_3d.clear();
        if self.simulation.is_running() {
            self.pointer_samples_3d = self.pointer_samples();
        }
    }

    /// This frame's pointer events in the 3D world, for the tick, from the
    /// pointers sampled before the HUD's controls updated: the touch zones
    /// had their fingers, the HUD what it takes. None while the simulation
    /// is off — the editor authoring, or paused: what was hovered is kept
    /// through it, and the first frame after tells what changed, as a
    /// HUD's hover is; a press is not held over it. A world that is no
    /// longer the same (an editor's Stop, an undo: a physics reset asked
    /// for) forgets every pointer without an exit — its entities are gone.
    pub(super) fn pick_pointers_3d(&mut self) {
        self.pointer_events_3d.clear();
        if self.simulation.reset_pending() {
            self.pointer_3d.reset();
        }
        if !self.simulation.is_running() {
            self.pointer_3d.pause();
            return;
        }
        let samples = std::mem::take(&mut self.pointer_samples_3d);
        self.pointer_3d.update(
            &self.world,
            &self.physics_world_3d,
            &samples,
            &mut self.pointer_events_3d,
        );
        // What a tool reading the log — the editor's game view test — can
        // count, at a level that costs nothing unless asked for.
        if log::log_enabled!(log::Level::Debug) {
            for event in &self.pointer_events_3d {
                let name = self
                    .world
                    .get::<fanalor_scene::Name>(event.entity)
                    .map_or_else(|| format!("{:?}", event.entity), |n| n.as_str().to_owned());
                log::debug!("pointer {:?}: {:?} on {name}", event.pointer, event.kind);
            }
        }
    }

    /// The events the last frame's pointers gave: what its tick was handed.
    pub(crate) fn pointer_events_3d(&self) -> &[crate::PointerEvent3D] {
        &self.pointer_events_3d
    }

    /// The pointers on the game's screen this frame: the mouse while the
    /// cursor is on it (or locked) and no finger is down, and every finger
    /// no zone and no control has.
    fn pointer_samples(&self) -> Vec<Sample> {
        let input = &self.input;
        // While a finger is down the fingers point, as the HUD's pointer
        // is a finger then (`app/ui_input.rs`): a platform that also
        // reports a touch as the mouse does not click twice.
        let cursor = self
            .mouse_on_screen()
            .filter(|_| input.touches().is_empty())
            .filter(|_| !input.is_unfocused() || input.lost_focus());
        let mut fingers = input.world_fingers().peekable();
        if cursor.is_none() && fingers.peek().is_none() {
            return Vec::new();
        }
        let lenses = Lenses::new(&self.world, input.screen());
        let blocks = self.hud_blocks();
        let mut samples: Vec<Sample> = fingers
            .map(|finger| {
                // Where it went down the frame it does, as the HUD reads it.
                let at = if finger.began {
                    finger.start
                } else {
                    finger.position
                };
                let edge = |on: bool| {
                    if on {
                        vec![MouseButton::Left]
                    } else {
                        Vec::new()
                    }
                };
                Sample {
                    pointer: crate::PointerId::Finger(finger.id),
                    ray: lenses.ray(at),
                    // A finger on a control is the UI's, and none of
                    // these; one on a panel is the world's no more than
                    // the mouse there.
                    hud: blocks(at),
                    pressed: edge(finger.began),
                    released: edge(finger.ended),
                    lifted: finger.ended,
                    cancelled: finger.was_cancelled(),
                }
            })
            .collect();
        if let Some(at) = cursor {
            samples.push(Sample {
                pointer: crate::PointerId::Mouse,
                ray: lenses.ray(at),
                hud: blocks(at),
                pressed: BUTTONS
                    .into_iter()
                    .filter(|&b| input.was_mouse_button_pressed(b))
                    .collect(),
                released: BUTTONS
                    .into_iter()
                    .filter(|&b| input.was_mouse_button_released(b))
                    .collect(),
                // The frame the focus goes the mouse is taken away; after
                // it, it points at nothing until the focus is back.
                lifted: input.is_unfocused(),
                cancelled: input.lost_focus(),
            });
        }
        samples
    }

    /// Where the mouse points on the game's screen, in pixels: the
    /// screen's middle while the cursor is locked — hidden where it was,
    /// moving the camera — as Unity's `EventSystem` and Godot's viewport
    /// read a locked mouse (a crosshair's aim); else the cursor while it
    /// is on the screen.
    fn mouse_on_screen(&self) -> Option<Vec2> {
        if self.game_window.cursor_grab() == crate::window::CursorGrab::Locked {
            let screen = self.input.screen();
            return screen.cmpgt(Vec2::ZERO).all().then_some(screen / 2.0);
        }
        self.input.cursor_on_screen()
    }

    /// Whether the HUD has a pointer at a point, pixels of the game's
    /// screen, while its controls run: over what takes a press, or over a
    /// drawn panel or image — not over text alone (Godot's defaults;
    /// `UiControls::blocks_pointer_at`). Laid out once for every pointer.
    fn hud_blocks(&self) -> impl Fn(Vec2) -> bool + '_ {
        let layout = (self.ui_controls_run() == Run::Yes)
            .then(|| UiLayout::from_world(&self.world, self.hud.points()));
        let scale = self.hud.scale();
        move |at| {
            let points = at / scale;
            layout.as_ref().is_some_and(|layout| {
                points.is_finite()
                    && self
                        .ui_controls
                        .blocks_pointer_at(&self.world, layout, points)
            })
        }
    }
}
