//! The viewport's 3D view: the 3D world through the editor's own camera,
//! a grid on the ground, a preview sun and sky where the scene has none.
//!
//! The 2D view's twin (docs/decisions/3d-overview.md, "The editor in 3D"): the viewport
//! shows one or the other, by [`dimension`]. Navigation is
//! [`camera::ViewportCamera3D`]'s, scoped to the view the way the 2D
//! camera's is ([`navigate`]); what the frame draws is asked of the core
//! as an [`EditorView3D`] every frame the view is up, so nothing of it —
//! the camera, the grid, the preview light — is ever in the world or in a
//! saved file. A click picks through the GPU's ID pass ([`picking`]) —
//! the icons of lights, cameras and sounds first ([`icons`]) — a box
//! selects on the CPU ([`marquee`]), a prefab dropped from the browser
//! lands on what is under the pointer ([`drop`]), and the selection is
//! outlined, and the gizmo (stage 147, [`crate::gizmo::update3d`]) moves,
//! turns and scales it. A selected joint draws its anchors, axis and
//! limits ([`joints`]), a selected skin its bones ([`bones`]) and a
//! selected ragdoll its bodies and links ([`ragdolls`]); in play, a drag
//! on a body pulls it ([`crate::grab3d`]). A prefab opened in context has
//! the scene it was opened from merged around it, at half strength and
//! out of the pick ([`crate::prefab_mode`]).

pub mod axis_view;
pub mod axis_widget;
pub mod bones;
pub mod bounds;
pub mod camera;
pub mod colliders;
pub mod dimension;
pub mod drop;
pub mod grid;
pub mod icons;
pub mod inset;
pub mod joints;
pub mod limbs;
pub mod lines3d;
pub mod marquee;
pub mod navigate;
pub mod outline;
pub mod overlays;
pub mod picking;
pub mod ragdolls;
pub mod user_state;
pub mod viewport;

use fanalor_core::egui::{Response, Ui};
use fanalor_core::UiFrame;
use fanalor_render::glam::Vec2;

use crate::editor::Editor;
use crate::gizmo::screen3d::Screen3D;
use crate::selection::Click;
use crate::snap3d::{self, SnapTo3D};
use marquee::Marquee3D;
use navigate::NavInput;
use outline::outlined;
use picking::{Asked3D, Picking3D};
pub use viewport::Viewport3D;

/// What the 3D view's tools hold between frames: the pick waited for and
/// the box being drawn.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Tools3D {
    /// The pick asked of the GPU, and what for.
    pub picking: Picking3D,
    /// The box being drawn, if any.
    pub marquee: Marquee3D,
    /// Clicks the bridge asked for (`view_click_3d`), each a share of the
    /// view from its top left, taken next frame as the mouse's are.
    pub clicks: Vec<Vec2>,
}

impl Tools3D {
    /// Lets go of the box and of the pick waited for: the world or the
    /// view they were made against is gone.
    pub fn cancel(&mut self) {
        self.picking.cancel();
        self.marquee.cancel();
        self.clicks.clear();
    }
}

/// One frame of the 3D view over the picture `scene` answered for: the
/// axis widget, navigation, the icons, the click, the box and the drop,
/// and the frame asked for — with the pick and the outline.
pub fn show(editor: &mut Editor, ui: &mut Ui, frame: &mut UiFrame<'_>, scene: &Response) {
    // Before navigation reads the pointer: a click on a tip is the
    // widget's, not a drag of the view.
    if let Some(view) = axis_widget::show(ui, scene.rect, &editor.view3d.camera) {
        editor.view3d.camera.set_axis_view(view);
    }
    let input = NavInput::read(ui, scene);
    let target = if input.frame {
        bounds::framed(frame.world, editor.selection.iter(), &|path| {
            frame.meshes().and_then(|meshes| meshes.bounds_of(path))
        })
    } else {
        None
    };
    let size = Vec2::new(scene.rect.width(), scene.rect.height());
    editor.view3d.camera.navigate(&input, size, target);
    let view = editor.view3d.view(size);
    for picked in frame.take_picked_3d() {
        answered(editor, frame, &picked);
    }
    let marks = icons::icons(frame.world, &view, scene.rect);
    let screen = Screen3D::new(view, size);
    let stance = editor.view3d.stance(editor.tool);
    // The gizmo gets first refusal, as in 2D: a handle over a mesh has to
    // be grabbable, and a drag on one must not also draw a box.
    let snap = SnapTo3D {
        grid: &editor.snap,
        meshes: frame.meshes(),
    };
    let outcome = match &screen {
        Some(screen) => editor.gizmo.update_3d(
            scene,
            frame.world,
            &editor.selection,
            screen,
            stance,
            &snap,
            &mut editor.euler_hints,
        ),
        None => {
            editor.gizmo.cancel_3d_drag();
            Default::default()
        }
    };
    // One history entry for the whole drag, named after the drag's own
    // tool, as in 2D — or after the snap that holds it.
    if outcome.dragging.is_some() {
        let tool = editor.gizmo.active_tool().unwrap_or(editor.tool);
        let label = editor.gizmo.snap_label_3d().unwrap_or(tool.label());
        editor.history.claim(label);
    }
    // End: the selection down to the floor, unless a drag holds it.
    if input.floor && outcome.dragging.is_none() {
        // While playing it drops in the play world, with no undo, as a
        // drag there moves.
        if let Some(meshes) = frame.meshes() {
            let tops = editor.selection.tops(frame.world);
            if editor.play.state() != crate::play::PlayState::Editing {
                snap3d::floor::drop_to_floor(frame.world, meshes, &tops).report();
            } else {
                let label = snap3d::floor::LABEL;
                snap3d::floor::drop_as_edit(editor, frame.world, meshes, &tops, label);
            }
        }
    }
    // While playing, a drag the gizmo did not take that starts on a
    // dynamic body pulls it, through a mouse joint, as in 2D.
    let playing = editor.play.state() == crate::play::PlayState::Playing;
    let grabbing = editor
        .grab3d
        .update(scene, frame, screen.as_ref(), outcome.consumed, playing);
    let taken = outcome.consumed || grabbing;
    let mut picks = Vec::new();
    if taken {
        editor.tools3d.marquee.cancel();
    } else {
        let taken = editor
            .tools3d
            .marquee
            .update(scene, frame.world, &view, &|path| {
                frame.meshes().and_then(|meshes| meshes.bounds_of(path))
            });
        if let Some(taken) = taken {
            editor.selection.take(&taken.entities, taken.extend);
        }
    }
    let modifiers = ui.input(|i| i.modifiers);
    if scene.clicked() && !modifiers.alt && !taken {
        if let Some(pointer) = scene.interact_pointer_pos() {
            let click = Click::from_modifiers(modifiers);
            match icons::icon_at(&marks, pointer) {
                Some(entity) => editor.selection.click(entity, click, &[]),
                None => {
                    let share = icons::share(scene.rect, pointer);
                    picks.push(editor.tools3d.picking.ask(share, Asked3D::Click(click)));
                }
            }
        }
    }
    for share in std::mem::take(&mut editor.tools3d.clicks) {
        picks.push(
            editor
                .tools3d
                .picking
                .ask(share, Asked3D::Click(Click::Replace)),
        );
    }
    // A release carrying an asset is a drop, not a click.
    if let Some(asset) = drop::released(editor, ui, scene) {
        match ui.ctx().pointer_interact_pos() {
            Some(pointer) => {
                let share = icons::share(scene.rect, pointer);
                picks.push(editor.tools3d.picking.ask(share, Asked3D::Drop(asset)));
            }
            None => log::warn!(
                "{} was released over the 3D view with no pointer position; not dropped",
                asset.path().as_str()
            ),
        }
    }
    let selection = &editor.selection;
    let aspect = size.x / size.y.max(1.0);
    let painter = ui.painter_at(scene.rect);
    for entity in selection.iter().filter(|&e| frame.world.is_alive(e)) {
        let segments = overlays::segments(frame.world, entity, aspect);
        lines3d::draw(&painter, &view, scene.rect, &segments);
        lines3d::draw(
            &painter,
            &view,
            scene.rect,
            &joints::segments(frame.world, entity),
        );
        lines3d::draw(
            &painter,
            &view,
            scene.rect,
            &limbs::segments(frame.world, entity),
        );
    }
    let wires = editor
        .collider_wires
        .segments(frame.world, selection.iter(), frame.meshes());
    lines3d::draw(&painter, &view, scene.rect, &wires);
    let meshes = editor.collider_wires.meshes(frame.meshes());
    let falls = ragdolls::segments(frame.world, selection.iter(), meshes);
    lines3d::draw(&painter, &view, scene.rect, &falls);
    let skeletons = bones::segments(frame.world, selection.iter());
    lines3d::draw(&painter, &view, scene.rect, &skeletons);
    icons::draw(ui, scene.rect, &marks, |e| selection.contains(e));
    if let Some(screen) = &screen {
        editor
            .gizmo
            .draw_3d(ui, scene, frame.world, selection, screen, stance);
    }
    editor.tools3d.marquee.draw(ui, scene.rect);
    let mut asked = editor
        .view3d
        .request(frame.world, editor.snap.step, editor.snap.show_grid);
    asked.picks = picks;
    // In context, the document the prefab was opened from, around it.
    asked.merged = editor.prefab_mode.merged();
    let (primary, others) = outlined(frame.world, &editor.selection);
    asked.selection.primary = primary;
    asked.selection.others = others;
    let pixels = size * ui.ctx().pixels_per_point();
    asked.inset = inset::asked(frame.world, &editor.selection, pixels);
    if let Some(camera) = asked.inset.map(|inset| inset.camera) {
        inset::draw(ui, scene.rect, frame.view_3d_inset(), camera);
    }
    frame.show_view_3d(asked);
}

/// Acts on a pick's answer: a click selects what it landed on (or clears,
/// with no key, over nothing); a drop lands its prefab.
fn answered(editor: &mut Editor, frame: &mut UiFrame<'_>, picked: &fanalor_core::Picked3D) {
    match editor.tools3d.picking.answer(picked) {
        Some(Asked3D::Click(click)) => match picked.entity {
            Some(entity) => editor.selection.click(entity, click, &[]),
            None if click == Click::Replace => editor.selection.clear(),
            None => {}
        },
        Some(Asked3D::Drop(dropped)) => {
            let at = drop::landing(picked, editor.view3d.camera.distance());
            drop::land(editor, frame, &dropped, at);
        }
        None => {}
    }
}
