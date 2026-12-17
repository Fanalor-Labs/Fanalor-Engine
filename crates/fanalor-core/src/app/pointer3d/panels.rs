//! The frame's pointers met with the UI panels standing in the 3D world
//! (stage 179b): a ray that meets a panel's plane nearer than the solid
//! collider it would hit gives that panel's controls their pointer, at
//! the point it met in the panel's points — and, where the panel stops a
//! pointer as the HUD does, nothing to the world. A pointer that went down
//! on a panel's control stays the panel's, wherever it goes, until it lets
//! go: a slider dragged off the panel's edge follows the plane.

use fanalor_ecs::{Entity, World};
use fanalor_physics3d::query3d;
use fanalor_physics3d::PhysicsWorld3D;
use fanalor_render::glam::{Affine3A, Vec2};
use fanalor_scene::camera3d::Ray3D;
use fanalor_scene::ui::{root, Pointer, UiRoot};
use fanalor_scene::{hierarchy, UiControls, UiLayout, UiPanel3D};
use winit::event::MouseButton;

use super::event::PointerId;
use super::sample::Sample;
use super::Pointer3D;
use crate::input::Input;

/// How far behind the solid surface a ray meets a panel may stand and
/// still have the pointer, in metres: a sign hung flush on a wall, its
/// plane on the wall's face to within rounding.
const FLUSH: f32 = 0.01;

/// A pointer on a panel this frame.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PanelPointer {
    /// The panel's entity.
    pub(crate) panel: Entity,
    /// Which pointer.
    pub(crate) by: PointerId,
    /// The pointer as the panel's controls read it, in its points.
    pub(crate) pointer: Pointer,
}

/// The panels' pointers: this frame's, and which pointer holds each panel
/// from its press to its release.
#[derive(Debug, Clone, Default)]
pub(crate) struct PanelPointers {
    now: Vec<PanelPointer>,
    held: Vec<(Entity, PointerId)>,
}

/// A panel a ray may meet: where it is drawn.
struct Placed {
    entity: Entity,
    panel: UiPanel3D,
    placement: Affine3A,
}

/// What the frame's pointers are met with.
pub(crate) struct Reach<'a> {
    pub(crate) world: &'a World,
    pub(crate) physics: &'a PhysicsWorld3D,
    pub(crate) pointer_3d: &'a Pointer3D,
    pub(crate) controls: &'a UiControls,
    pub(crate) input: &'a Input,
}

impl PanelPointers {
    /// Meets each of `samples`' rays with the interactive panels, nearest
    /// first, within [`Pointer3D`]'s reach and no further than the solid
    /// collider the ray would hit (its filter): the first panel that stops
    /// the pointer there — its controls, its drawn elements, anywhere
    /// while its list is open or its field typed in
    /// (`UiControls::blocks_pointer_at`) — has that pointer, and the
    /// sample is marked the UI's: the world sees nothing of it. A panel's
    /// bare part or text alone lets the ray on, to a panel behind or the
    /// world. One pointer per panel, the first to reach it. A pointer a
    /// panel holds meets that panel's plane wherever it is.
    ///
    /// While a panel's list is open or its field typed in, every pointer
    /// is the UI's, as the HUD's are then: a press anywhere closes the
    /// list or ends the typing, and is no world's.
    pub(crate) fn reach(&mut self, reach: Reach<'_>, samples: &mut [Sample]) {
        self.now.clear();
        let Reach {
            world,
            physics,
            pointer_3d,
            controls,
            input,
        } = reach;
        // A pointer gone lets go of what it held: its release, on no point.
        let gone: Vec<(Entity, PointerId)> = self
            .held
            .iter()
            .copied()
            .filter(|(_, by)| samples.iter().all(|s| s.pointer != *by))
            .collect();
        for (panel, by) in gone {
            self.now.push(PanelPointer {
                panel,
                by,
                pointer: Pointer {
                    went_up: true,
                    ..Pointer::default()
                },
            });
        }
        let panels: Vec<Placed> = if root::has_panels(world) {
            world
                .query::<UiPanel3D>()
                .filter(|(_, panel)| panel.interactive)
                .map(|(entity, panel)| Placed {
                    entity,
                    panel: *panel,
                    placement: hierarchy::drawn_matrix_3d(world, entity),
                })
                .collect()
        } else {
            Vec::new()
        };
        // A panel gone, or made a sign, holds nothing: its pointer is the
        // world's again from this frame.
        self.held
            .retain(|(held, _)| panels.iter().any(|p| p.entity == *held));
        if panels.is_empty() {
            return;
        }
        let reach_metres = pointer_3d.reach();
        for sample in samples.iter_mut() {
            let holder = self
                .held
                .iter()
                .find(|(_, by)| *by == sample.pointer)
                .and_then(|(panel, _)| panels.iter().find(|p| p.entity == *panel));
            if let Some(held) = holder {
                // Off every 3D camera it is on no point, and still lets go.
                let at = sample
                    .ray
                    .and_then(|ray| held.panel.hit(held.placement, ray))
                    .map(|hit| hit.point);
                self.give(held.entity, sample, at, input);
                sample.ui = true;
                continue;
            }
            let Some(ray) = sample.ray else {
                continue;
            };
            if sample.ui {
                continue;
            }
            let met = met(&panels, ray, reach_metres);
            if met.is_empty() {
                continue;
            }
            let solid = query3d::ray_from_outside(
                world,
                physics,
                ray.origin,
                ray.direction,
                reach_metres,
                pointer_3d.filter(),
            );
            for (placed, point, distance) in met {
                if solid.is_some_and(|hit| hit.distance + FLUSH < distance) {
                    break;
                }
                let Some(picture) = placed.panel.picture() else {
                    continue;
                };
                let layout = UiLayout::panel(world, placed.entity, picture.points);
                if !controls.blocks_pointer_at(world, &layout, point) {
                    continue;
                }
                sample.ui = true;
                if self.now.iter().all(|p| p.panel != placed.entity) {
                    self.give(placed.entity, sample, Some(point), input);
                }
                break;
            }
        }
        if takes_every_press(world, controls, &panels) {
            for sample in samples.iter_mut() {
                sample.ui = true;
            }
        }
    }

    /// Gives `panel` `sample`'s pointer at `at`, its points.
    fn give(&mut self, panel: Entity, sample: &Sample, at: Option<Vec2>, input: &Input) {
        let left = |buttons: &[MouseButton]| buttons.contains(&MouseButton::Left);
        let mouse = sample.pointer == PointerId::Mouse;
        // A pointer gone after this frame lets go with it.
        let released = left(&sample.released) || sample.lifted;
        self.now.retain(|p| p.panel != panel);
        self.now.push(PanelPointer {
            panel,
            by: sample.pointer,
            pointer: Pointer {
                // Taken away, not let go of: released on no point, so it
                // clicks nothing (Bevy's `Cancel`, 178's rule).
                position: at.filter(|_| !sample.cancelled),
                went_down: left(&sample.pressed),
                went_up: released || sample.cancelled,
                scroll: if mouse {
                    Vec2::new(0.0, input.scroll_delta())
                } else {
                    Vec2::ZERO
                },
                extend: input.typing().shift(),
            },
        });
    }

    /// After the controls' update: each panel whose control a pointer
    /// holds keeps that pointer until it lets go; the rest are let go of.
    pub(crate) fn settle(&mut self, controls: &UiControls) {
        self.held
            .retain(|(panel, _)| controls.held_on(UiRoot::Panel(*panel)).is_some());
        for now in &self.now {
            let holds = controls.held_on(UiRoot::Panel(now.panel)).is_some();
            let known = self.held.iter().any(|(panel, _)| *panel == now.panel);
            if holds && !known {
                self.held.push((now.panel, now.by));
            }
        }
    }

    /// Lets go of every pointer: the world they were on is gone.
    pub(crate) fn reset(&mut self) {
        self.now.clear();
        self.held.clear();
    }
}

/// The panels `ray` meets on a face they show, inside their edges and
/// within `reach` metres, nearest first: each panel, the point in its
/// points, and how far along the ray.
fn met(panels: &[Placed], ray: Ray3D, reach: f32) -> Vec<(&Placed, Vec2, f32)> {
    let mut met: Vec<(&Placed, Vec2, f32)> = panels
        .iter()
        .filter_map(|placed| {
            let hit = placed.panel.hit(placed.placement, ray)?;
            (placed.panel.shows(&hit) && hit.distance <= reach).then_some((
                placed,
                hit.point,
                hit.distance,
            ))
        })
        .collect();
    met.sort_by(|a, b| a.2.total_cmp(&b.2));
    met
}

/// Whether the controls take every press on a panel's account: its
/// dropdown's list open, or its text field typed in.
fn takes_every_press(world: &World, controls: &UiControls, panels: &[Placed]) -> bool {
    let owner = controls.open_list().or_else(|| controls.editing(world));
    let Some(UiRoot::Panel(panel)) = owner.map(|e| root::root_of(world, e)) else {
        return false;
    };
    panels
        .iter()
        .find(|p| p.entity == panel)
        .and_then(|p| p.panel.picture())
        .is_some_and(|picture| {
            let layout = UiLayout::panel(world, panel, picture.points);
            controls.takes_every_press(world, &layout)
        })
}

/// The panels whose controls run this frame, each laid out on its points:
/// every panel a pointer is on, every one the controls keep a pointer's
/// state for, and the ones the focus and an open list are on. Each alive,
/// interactive and with a picture.
pub(crate) fn panel_layouts(
    world: &World,
    controls: &UiControls,
    pointers: &PanelPointers,
) -> Vec<(Entity, UiLayout, Pointer)> {
    if !root::has_panels(world) {
        return Vec::new();
    }
    let mut out: Vec<(Entity, UiLayout, Pointer)> = Vec::new();
    let pointed = pointers.now.iter().map(|p| (p.panel, p.pointer));
    let kept = controls
        .roots()
        .chain(controls.focused().map(|e| root::root_of(world, e)))
        .chain(controls.open_list().map(|e| root::root_of(world, e)))
        .filter_map(|root| match root {
            UiRoot::Panel(panel) => Some((panel, Pointer::default())),
            _ => None,
        });
    for (panel, pointer) in pointed.chain(kept) {
        if out.iter().any(|(known, _, _)| *known == panel) {
            continue;
        }
        let picture = world
            .get::<UiPanel3D>(panel)
            .filter(|p| p.interactive)
            .and_then(UiPanel3D::picture);
        if let Some(picture) = picture.filter(|_| world.is_alive(panel)) {
            out.push((
                panel,
                UiLayout::panel(world, panel, picture.points),
                pointer,
            ));
        }
    }
    out
}
