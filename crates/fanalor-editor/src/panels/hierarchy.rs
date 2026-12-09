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

use fanalor_core::egui::{self, RichText, Ui};
use fanalor_core::UiFrame;
use fanalor_ecs::World;
use fanalor_scene::hierarchy;
use fanalor_scene::SceneId;

use crate::editor::Editor;
use crate::search::hierarchy::filter;
use crate::search::Query;

mod create;
mod reparent;
mod tree;

use reparent::{apply, Reparent};
use tree::Walk;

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

            let dropped = tree::draw(ui, frame.world, &editor.selection, roots, &mut walk);

            if let Some(child) = dropped {
                walk.request = Some(Reparent {
                    child,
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
