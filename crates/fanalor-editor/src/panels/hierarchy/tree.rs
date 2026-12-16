//! The tree the hierarchy draws: one row per entity, its children
//! indented under it, and what the walk collects for the panel to act on.

use std::collections::HashSet;

use fanalor_core::egui::{
    self, Align2, CursorIcon, Frame, RichText, Sense, TextStyle, Ui, UiBuilder, Vec2,
};
use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::{self, HierarchyError};
use fanalor_scene::SceneId;

use super::reparent::Reparent;
use crate::drag;
use crate::search::hierarchy::{label, HierarchyFilter};
use crate::selection::{Click, Selection};

/// How far one level of nesting is indented, in points.
///
/// Enough to read the shape of a deep tree in a 200-point panel, and not so
/// much that four levels push a name off the edge.
const INDENT: f32 = 14.0;

/// What a walk over the tree collects, acted on once it is over: a drop
/// would change the links being walked, and a Shift-click's range needs the
/// rows below the clicked one too.
#[derive(Default)]
pub(super) struct Walk {
    /// Every row drawn, so a parent cycle stops rather than recursing.
    pub(super) drawn: HashSet<Entity>,
    /// The rows in the order they are shown, top to bottom.
    pub(super) order: Vec<Entity>,
    /// The drop a row (or the space below the tree) took, applied once the
    /// walk is over.
    pub(super) request: Option<Reparent>,
    /// The row clicked and how — replace, toggle or extend — applied once
    /// the walk is over, when `order` holds every row a Shift-click spans.
    pub(super) click: Option<(Entity, Click)>,
    /// What a search left to show; `None` shows everything.
    pub(super) filter: Option<HierarchyFilter>,
    /// Every row's children, read once for the whole walk: asking the world
    /// per row made the panel quadratic in the entity count.
    pub(super) children: hierarchy::ChildIndex,
}

/// The tree in a scroll area that is one drop zone: every root and its
/// rows, then the rows a parent cycle cut off. Answers the entity dropped
/// below the tree, to unparent.
pub(super) fn draw(
    ui: &mut Ui,
    world: &World,
    selection: &Selection,
    roots: Vec<Entity>,
    walk: &mut Walk,
) -> Option<Entity> {
    // The whole tree is one drop zone, so releasing over the empty
    // space below the last row unparents. A row that took the payload
    // first has already consumed it — `dnd_release_payload` takes
    // rather than peeks — so this only fires for a drop that hit no
    // row.
    let (_, dropped) = egui::ScrollArea::vertical()
        .show(ui, |ui| {
            ui.dnd_drop_zone::<Entity, _>(Frame::default(), |ui| {
                for root in roots {
                    row(ui, world, selection, root, walk);
                }
                // A parent cycle in a hand-edited file leaves entities
                // that are neither roots nor reachable from one. They
                // are in the scene and they save, so they are drawn —
                // at the top level, which is the only honest place for
                // an entity whose parent is itself.
                for orphan in unreachable(world, &walk.drawn) {
                    row(ui, world, selection, orphan, walk);
                }
                // Fills the panel, so the drop zone covers the empty
                // space below the tree rather than only the rows — and
                // says what releasing there does, because an empty
                // area that is secretly a target is not a target.
                let free = egui::vec2(ui.available_width(), ui.available_height());
                if egui::DragAndDrop::has_payload_of_type::<Entity>(ui.ctx()) {
                    let (rect, _) = ui.allocate_exact_size(free, Sense::hover());
                    ui.painter().text(
                        rect.center_top() + Vec2::new(0.0, 8.0),
                        Align2::CENTER_TOP,
                        "drop here to unparent",
                        TextStyle::Small.resolve(ui.style()),
                        ui.visuals().weak_text_color(),
                    );
                } else {
                    ui.allocate_space(free);
                }
            })
        })
        .inner;
    dropped.map(|entity| *entity)
}

/// One entity's row, then its children indented under it.
fn row(ui: &mut Ui, world: &World, selection: &Selection, entity: Entity, walk: &mut Walk) {
    // The guard against a cycle: an entity is drawn once, and a link that
    // points back up the tree stops here instead of recursing forever.
    if !walk.drawn.insert(entity) {
        return;
    }
    // Under a search, a row is drawn if it matches or holds a match; a
    // holder alone is dimmed, so the matches are what reads.
    let text = match &walk.filter {
        Some(found) if !found.shown.contains(&entity) => return,
        Some(found) if !found.matched.contains(&entity) => {
            RichText::new(label(world, entity)).weak()
        }
        _ => RichText::new(label(world, entity)),
    };
    // The row's place in the walk keys its ids, not the entity it shows,
    // and its children's ids hang off its own. egui checks each pass for a
    // rect a new id claims ("changed id between passes"): keyed by entity
    // or by egui's running count, a spawn, despawn or reparent handed a
    // row's rect to another row's id. By place, the row at a rect keeps
    // its id; what it shows is what changes — a list view's recycled rows.
    let place = ui.id().with(("hierarchy-row", walk.order.len()));
    walk.order.push(entity);
    ui.scope_builder(UiBuilder::new().id(place), |ui| {
        contents(ui, world, selection, entity, text, walk);
    });
}

/// A row's own label, its drag and drop, then its children indented under
/// it.
fn contents(
    ui: &mut Ui,
    world: &World,
    selection: &Selection,
    entity: Entity,
    text: RichText,
    walk: &mut Walk,
) {
    let selected = selection.contains(entity);
    // A row is a click target first and a drag source second, which is the
    // order Unity's hierarchy works in: a click selects, and only a press that
    // moves past egui's drag threshold picks the row up. `dnd_drag_source`
    // interacts with `Sense::drag()` alone, which swallows nearly every click —
    // the entity became almost impossible to select. `dnd_set_drag_payload`
    // publishes the payload on `drag_started` instead, so both gestures live on
    // one response and neither has to win a race with the other.
    let response = ui.selectable_label(selected, text).interact(Sense::drag());

    response.dnd_set_drag_payload(entity);
    if response.dragged() {
        // The only cursor feedback left once the row senses click too:
        // `dnd_set_drag_payload` deliberately withholds its `Grab` icon from a
        // clickable widget, which is why hovering no longer reads as "move me".
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        // What is held, not what this row shows: rows are keyed by place, so
        // a tree that reorders mid-drag hands the drag to whichever row now
        // stands there, while the payload stays the entity picked up.
        let held = egui::DragAndDrop::payload::<Entity>(ui.ctx()).map_or(entity, |held| *held);
        drag::ghost(ui, &label(world, held));
    }

    // What the drop would do, drawn while the pointer is still moving. A drag
    // with no target feedback is the complaint every hierarchy gets: the row
    // under the cursor has to say "this one becomes my parent" *before* the
    // release, and a target the rules refuse has to say so too rather than
    // swallowing the drop silently.
    if let Some(held) = response.dnd_hover_payload::<Entity>() {
        match hierarchy::can_parent(world, *held, entity) {
            Ok(()) => drag::outline(ui, response.rect, ui.visuals().selection.bg_fill),
            // `Itself` is the row the drag started on, and marking your own row
            // as rejected reads as a broken panel rather than as a rule.
            Err(HierarchyError::Itself) => {}
            Err(_) => {
                ui.ctx().set_cursor_icon(CursorIcon::NoDrop);
                drag::outline(ui, response.rect, ui.visuals().error_fg_color);
            }
        }
    }

    if response.clicked() {
        let click = Click::from_modifiers(ui.input(|i| i.modifiers));
        walk.click = Some((entity, click));
    }
    if let Some(dragged) = response.dnd_release_payload::<Entity>() {
        walk.request = Some(Reparent {
            child: *dragged,
            parent: Some(entity),
        });
    }

    // Copied out: the rows below borrow the walk mutably.
    let children = walk.children.children(entity).to_vec();
    if children.is_empty() {
        return;
    }
    // `indent` rather than a manual offset: it also draws the vertical line
    // that makes a deep tree readable. The spacing is set before the call, not
    // inside it — `indent` reads the spacing of the `Ui` it is called on.
    ui.spacing_mut().indent = INDENT;
    ui.indent("hierarchy-children", |ui| {
        for child in children {
            row(ui, world, selection, child, walk);
        }
    });
}

/// Scene entities the walk from the roots never reached — but a ragdoll's
/// parts, which are the simulation's and not the scene's, as
/// `hierarchy::roots` leaves them out.
fn unreachable(world: &World, drawn: &HashSet<Entity>) -> Vec<Entity> {
    let parts = world.components::<fanalor_scene::RagdollPart3D>();
    let mut left: Vec<Entity> = world
        .query::<SceneId>()
        .map(|(entity, _)| entity)
        .filter(|entity| !drawn.contains(entity))
        .filter(|entity| !parts.is_some_and(|parts| parts.contains(*entity)))
        .collect();
    left.sort_unstable_by_key(Entity::index);
    left
}

// egui compares widget rects between passes only under `debug_assertions`;
// in a release build there is no warning to count.
#[cfg(all(test, debug_assertions))]
mod tests;
