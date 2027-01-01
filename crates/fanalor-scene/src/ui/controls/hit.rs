//! Where a press lands: the usable control under a point, and whether the
//! controls would take a press there at all — on a control, or anywhere
//! while a list is open or a field is typed in — what decides, before a
//! finger is given to a touch zone, that it is the UI's instead
//! (decision 170a, "the UI pointer").

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;

use super::{focus, UiControls};
use crate::ui::layout::UiLayout;
use crate::ui::UiDropdown;

impl UiControls {
    /// Whether a press at `at`, in points, would be the controls': on a
    /// usable control (a label or a handle counts as the control it is
    /// part of), or anywhere while a dropdown's list is open — a press off
    /// the list closes it — or while a text field is typed in — a press off
    /// it ends the typing. Elements that are no control — a panel, a label
    /// of nothing, a full-screen container — take no press otherwise: a
    /// finger on them is the game's.
    ///
    /// The open list and the typed-in field count only while they are
    /// alive and usable (laid out, not hidden), as
    /// [`update`](Self::update) keeps them. Read on the layout of the frame
    /// the press comes in, before `update` runs on it.
    pub fn takes_press_at(&self, world: &World, layout: &UiLayout, at: Vec2) -> bool {
        self.takes_every_press(world, layout) || control_at(world, layout, at).is_some()
    }

    /// Whether a press at `at`, in points, would be the controls' for one
    /// reason alone: a text field is typed in, and a press off it ends the
    /// typing. On a control, or with a list open, it is not.
    pub fn only_typing_takes_press_at(&self, world: &World, layout: &UiLayout, at: Vec2) -> bool {
        !self.list_open(world, layout)
            && self.typed_in(world, layout)
            && control_at(world, layout, at).is_none()
    }

    /// Whether the HUD stops a pointer at `at`, in points, from reaching
    /// what is behind it — the 3D world's pickables (stage 178): where its
    /// controls [take a press](Self::takes_press_at), or over a drawn
    /// element — a panel or an image, a `Sprite2D` on a `UiRect` — as
    /// Godot's controls and panels stop the mouse by default
    /// (`MOUSE_FILTER_STOP`). Text alone does not, as a Godot `Label`
    /// ignores it: a score or a caption over the world is clicked through.
    /// A touch zone's finger is not asked: 170a gives a finger on a panel
    /// to the zone under it.
    pub fn blocks_pointer_at(&self, world: &World, layout: &UiLayout, at: Vec2) -> bool {
        self.takes_press_at(world, layout, at) || drawn_at(world, layout, at)
    }

    /// Whether the controls take a press wherever it lands: a dropdown's
    /// list is open, or a text field is typed in — on `layout`, the root
    /// the list or the field is laid out on; on another root's layout,
    /// neither counts.
    pub fn takes_every_press(&self, world: &World, layout: &UiLayout) -> bool {
        self.list_open(world, layout) || self.typed_in(world, layout)
    }

    /// Whether a dropdown's list is open, its dropdown usable on `layout`.
    fn list_open(&self, world: &World, layout: &UiLayout) -> bool {
        self.open_list
            .filter(|&owner| live(world, layout, owner))
            .and_then(|owner| world.get::<UiDropdown>(owner))
            .is_some_and(|dropdown| dropdown.open)
    }

    /// Whether a text field usable on `layout` is typed in.
    fn typed_in(&self, world: &World, layout: &UiLayout) -> bool {
        self.editing(world)
            .is_some_and(|field| live(world, layout, field))
    }
}

/// Whether `entity` is there and takes input now.
fn live(world: &World, layout: &UiLayout, entity: Entity) -> bool {
    world.is_alive(entity) && focus::usable(world, layout, entity)
}

/// The usable control a pointer at `at` is over: the topmost element
/// there, or the nearest control above it, if it takes input now.
pub(super) fn control_at(world: &World, layout: &UiLayout, at: Vec2) -> Option<Entity> {
    crate::ui::element_at(world, layout, at)
        .and_then(|hit| focus::control_owning(world, hit))
        .filter(|&e| focus::usable(world, layout, e))
}

/// Whether a drawn element — a `Sprite2D` on a `UiRect`, shown — covers
/// `at`.
fn drawn_at(world: &World, layout: &UiLayout, at: Vec2) -> bool {
    world
        .query::<crate::Sprite2D>()
        .any(|(entity, _)| layout.visible(entity).is_some_and(|rect| rect.contains(at)))
}
