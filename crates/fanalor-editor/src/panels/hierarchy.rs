//! Left panel: the scene as a tree, and which entities are selected — a
//! click selects one, Ctrl-click toggles one, Shift-click takes the rows
//! between.
//!
//! Rows are drag sources and drop targets both, which is how every engine's
//! hierarchy reparents: drop onto a row to become its child, drop below the
//! tree to become a root. The drop is applied *after* the tree is drawn — a
//! reparent while walking the links would change the list being walked.
//!
//! The search box over it filters the tree to what matches — by name, and
//! by component with `t:` (see [`crate::search`]) — keeping each match's
//! parents, dimmed, so it is shown where it lives.

use fanalor_core::egui::{self, Align2, Frame, RichText, Sense, TextStyle, Ui, Vec2};
use fanalor_core::UiFrame;
use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy;
use fanalor_scene::SceneId;

use crate::editor::Editor;
use crate::search::hierarchy::filter;
use crate::search::Query;

mod create;
mod reparent;
mod tree;

use reparent::{apply, Reparent};
use tree::{row, unreachable, Walk};

pub fn show(editor: &mut Editor, ui: &mut Ui, frame: &mut UiFrame<'_>) {
    egui::Panel::left("hierarchy")
        .default_size(200.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Hierarchy");
                create::show(editor, ui, frame);
            });
            ui.add(
                egui::TextEdit::singleline(&mut editor.hierarchy_search)
                    .hint_text("search: name, t:Sprite…")
                    .desired_width(f32::INFINITY),
            )
            .on_hover_text("words in the name, and t: a component every match has");
            ui.separator();

            // Predicate is identity, not appearance — the same rule `Clear`
            // and `save` use for what counts as "in the scene". Querying
            // `Sprite2D` would hide an identity-carrying entity that has no
            // `Sprite2D` (loadable from a hand-edited file today, a future
            // light or camera entity tomorrow) even though it is savable,
            // loadable and clearable; this list, and only this list, would
            // then disagree about what the scene contains.
            let roots = hierarchy::roots(frame.world);
            if roots.is_empty() && scene_is_empty(frame.world) {
                ui.label(RichText::new("nothing in the scene").italics().weak());
                return;
            }

            let mut walk = Walk {
                children: hierarchy::ChildIndex::new(frame.world),
                ..Walk::default()
            };
            let query = Query::parse(&editor.hierarchy_search);
            if !query.is_empty() {
                let found = filter(frame.world, &editor.registry, &query);
                if !found.unknown.is_empty() {
                    ui.label(
                        RichText::new(format!(
                            "no component is called {}",
                            found.unknown.join(", ")
                        ))
                        .color(ui.visuals().error_fg_color),
                    );
                    return;
                }
                if found.matched.is_empty() {
                    ui.label(RichText::new("no entity matches").italics().weak());
                    return;
                }
                walk.filter = Some(found);
            }

            // The whole tree is one drop zone, so releasing over the empty
            // space below the last row unparents. A row that took the payload
            // first has already consumed it — `dnd_release_payload` takes
            // rather than peeks — so this only fires for a drop that hit no
            // row.
            let (_, dropped) = egui::ScrollArea::vertical()
                .show(ui, |ui| {
                    ui.dnd_drop_zone::<Entity, _>(Frame::default(), |ui| {
                        for root in roots {
                            row(editor, ui, frame, root, &mut walk);
                        }
                        // A parent cycle in a hand-edited file leaves entities
                        // that are neither roots nor reachable from one. They
                        // are in the scene and they save, so they are drawn —
                        // at the top level, which is the only honest place for
                        // an entity whose parent is itself.
                        for orphan in unreachable(frame.world, &walk.drawn) {
                            row(editor, ui, frame, orphan, &mut walk);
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

            if let Some(child) = dropped {
                walk.request = Some(Reparent {
                    child: *child,
                    parent: None,
                });
            }

            if let Some((entity, click)) = walk.click {
                editor.selection.click(entity, click, &walk.order);
            }
            if let Some(reparent) = walk.request {
                apply(editor, frame, reparent);
            }
        });
}

/// Whether the scene holds nothing at all.
///
/// Distinct from "no roots": a scene whose every entity is in a parent cycle
/// has no roots and is not empty, and saying "nothing in the scene" over a file
/// that has just been opened is the worst possible answer.
fn scene_is_empty(world: &World) -> bool {
    world.query::<SceneId>().next().is_none()
}
