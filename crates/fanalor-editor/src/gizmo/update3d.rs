//! The gizmo in the 3D view: reading the pointer, deciding whether a press
//! grabs a handle, writing the drag to the world, drawing it.
//!
//! The frame around the pure parts, as [`Gizmo::update`] is for 2D:
//! [`Layout3D`] decides which handle is under the pointer, [`Drag3D`] what
//! the drag does, [`Held3D`] writes it to what it carries. A release ends
//! the drag wherever it happens; Escape ends it with everything put back;
//! a primary despawned mid-drag ends it; a
//! click (no drag) is left to the view to select with, so the inside of
//! the rotate gizmo still selects what is under it, as in 2D.
//!
//! The 3D snaps ride on the same drag (stage 180, [`crate::snap3d`]): a
//! press with V held near one of the selection's vertices grabs that
//! vertex before any handle, and while a drag is held its anchor lands on
//! the vertex under the pointer, or — Ctrl+Shift on the move gizmo's
//! centre — the selection sits on the surface under it.

use fanalor_core::egui::{Context, Key, PointerButton, Response, Ui};
use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_scene::Transform3D;

use super::change3d::Change3D;
use super::drag3d::Drag3D;
use super::grip3d::{Basis3D, Grip3D};
use super::handle3d::{HandlePivot, HandleSpace};
use super::held3d::{Carried3D, Held3D};
use super::layout3d::Layout3D;
use super::screen3d::Screen3D;
use super::{draw3d, Gizmo, GizmoOutcome};
use crate::euler_hint::EulerHints;
use crate::selection::Selection;
use crate::snap3d::{held as snapped, SnapTo3D};
use crate::tool::Tool;

/// How the 3D gizmo stands: the tool, and the toolbar's two switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stance3D {
    /// The active tool.
    pub tool: Tool,
    /// Global or local axes.
    pub space: HandleSpace,
    /// On the primary or at the selection's centre.
    pub pivot: HandlePivot,
}

impl Gizmo {
    /// Applies one frame of interaction in the 3D view shown by `response`
    /// through `screen`, reporting what it did: grabs a handle on a left
    /// drag's start (not with Alt, which orbits), follows a live drag —
    /// snapped by `snap`, Ctrl flipping it — and ends it on the release.
    /// A turn shows its angles through `hints`.
    // The frame's input, world, selection and view, each owned by a different
    // part of the editor; a struct would exist for this one call.
    #[allow(clippy::too_many_arguments)]
    pub fn update_3d(
        &mut self,
        response: &Response,
        world: &mut World,
        selection: &Selection,
        screen: &Screen3D,
        stance: Stance3D,
        snap: &SnapTo3D<'_>,
        hints: &mut EulerHints,
    ) -> GizmoOutcome {
        let corner = response.rect.min;
        let local = |p: fanalor_core::egui::Pos2| Vec2::new(p.x - corner.x, p.y - corner.y);
        let pointer = response
            .interact_pointer_pos()
            .or(response.hover_pos())
            .map(local);
        let vertex_keys = holds_v(&response.ctx);
        self.vertex_hint = None;

        if let Some(held) = self.held3d.as_mut() {
            // Escape: everything back where the drag found it, and no claim
            // this frame, so the history sees no change and records none.
            let escaped = !response.ctx.egui_wants_keyboard_input()
                && response.ctx.input(|input| input.key_pressed(Key::Escape));
            if escaped {
                held.restore(world);
                self.cancel_3d_drag();
                return GizmoOutcome {
                    consumed: true,
                    dragging: None,
                };
            }
            // The release ends the drag wherever it happens — after the
            // pointer's last position is written, so a quick flick lands
            // where it was let go.
            let released = !response.is_pointer_button_down_on();
            let mut live = true;
            if let Some((at, ray)) = pointer.and_then(|p| Some((p, screen.ray(p)?))) {
                let modifiers = response.ctx.input(|input| input.modifiers);
                let keys = snapped::SnapKeys {
                    vertex: vertex_keys,
                    surface: modifiers.command && modifiers.shift,
                };
                let snapped = snapped::change(held, world, snap, screen, (at, &ray), keys);
                // Ctrl held for the surface snap is not Ctrl's grid flip:
                // off every surface the grid snaps as the menu says.
                let flip = modifiers.command && !keys.surface;
                let change = match snapped {
                    Some(change) => change,
                    None => held
                        .drag
                        .change(ray, snap.grid.increment(held.drag.tool, flip)),
                };
                live = held.apply(world, change, hints);
                // The target the anchor landed on, marked.
                self.vertex_hint = match (held.anchor, snapped) {
                    (Some(anchor), Some(Change3D::Move(by))) => screen.project(anchor + by),
                    _ => None,
                };
            }
            let dragging = Some(held.primary());
            if released || !live {
                self.cancel_3d_drag();
                return GizmoOutcome {
                    consumed: true,
                    dragging: None,
                };
            }
            return GizmoOutcome {
                consumed: true,
                dragging,
            };
        }

        let carried = Carried3D::of(world, selection, stance.tool, stance.space, stance.pivot);
        let layout = carried
            .as_ref()
            .and_then(|carried| Layout3D::new(stance.tool, screen, &carried.frame));
        self.hot3d = match (&layout, pointer) {
            (Some(layout), Some(pointer)) if response.hovered() && !vertex_keys => {
                layout.handle_at(pointer)
            }
            _ => None,
        };
        if let (true, Some(pointer)) = (vertex_keys && response.hovered(), pointer) {
            self.vertex_hint = snapped::vertex_under(world, selection, snap, screen, pointer)
                .and_then(|vertex| screen.project(vertex));
        }

        let alt = response.ctx.input(|input| input.modifiers.alt);
        if alt || !response.drag_started_by(PointerButton::Primary) {
            return GizmoOutcome::default();
        }
        // Where the press was, not where the pointer is once egui calls it
        // a drag a few points later: the handle under the press is the one
        // meant.
        let Some(press) = response
            .ctx
            .input(|input| input.pointer.press_origin())
            .map(local)
            .or(pointer)
        else {
            return GizmoOutcome::default();
        };
        // V held: the selection's vertex under the press, before any handle.
        let vertex = vertex_keys
            .then(|| snapped::grab_vertex(world, selection, snap, screen, press, hints))
            .flatten();
        if let Some(held) = vertex {
            let dragging = Some(held.primary());
            self.hot3d = None;
            self.held3d = Some(held);
            return GizmoOutcome {
                consumed: true,
                dragging,
            };
        }
        let (Some(carried), Some(layout)) = (carried, layout) else {
            return GizmoOutcome::default();
        };
        let Some(handle) = layout.handle_at(press) else {
            return GizmoOutcome::default();
        };
        let (Some(ray), Some(basis)) =
            (screen.ray(press), Basis3D::of(screen, carried.frame.origin))
        else {
            return GizmoOutcome::default();
        };
        let grip = Grip3D {
            tool: stance.tool,
            handle,
            frame: carried.frame,
            space: stance.space,
            basis,
            start_scale: world
                .get::<Transform3D>(carried.primary_entity)
                .map_or(carried.primary.scale, |local| local.scale),
        };
        // A plane seen edge-on meets the press nowhere: not a grab.
        let Some(drag) = Drag3D::begin(grip, ray) else {
            return GizmoOutcome::default();
        };
        let held = Held3D::new(drag, carried.primary_entity, carried.entities, world, hints);
        let dragging = Some(held.primary());
        self.hot3d = Some(handle);
        self.held3d = Some(held);
        GizmoOutcome {
            consumed: true,
            dragging,
        }
    }

    /// Draws the gizmo over the selection in the 3D view's `response`
    /// rectangle — a live drag's tool, else `stance`'s.
    pub fn draw_3d(
        &self,
        ui: &Ui,
        response: &Response,
        world: &World,
        selection: &Selection,
        screen: &Screen3D,
        stance: Stance3D,
    ) {
        let painter = ui.painter_at(response.rect);
        if let Some(at) = self.vertex_hint {
            draw3d::vertex_mark(&painter, response.rect.min, at);
        }
        let tool = self.active_tool().unwrap_or(stance.tool);
        let Some(carried) = Carried3D::of(world, selection, tool, stance.space, stance.pivot)
        else {
            return;
        };
        let Some(layout) = Layout3D::new(tool, screen, &carried.frame) else {
            return;
        };
        draw3d::draw(&painter, response.rect.min, &layout, self.hot3d);
    }
}

/// Whether V is held for the view: not while a text field has the keys.
fn holds_v(ctx: &Context) -> bool {
    !ctx.egui_wants_keyboard_input() && ctx.input(|input| input.key_down(Key::V))
}

#[cfg(test)]
mod tests;
