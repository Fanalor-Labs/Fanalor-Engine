//! Which tooltips show: on each root, the hovered element's after its
//! delay, else the focused control's.

use fanalor_ecs::{Entity, World};

use super::roots::Frame;
use super::{UiControls, UiInput};
use crate::hierarchy;
use crate::ui::UiTooltip;

impl UiControls {
    /// Counts, on each root, the tooltip under its pointer — or, with the
    /// pointer on none, the focused control's when the focus is on that
    /// root — and shows each once its delay has passed; hides every other.
    /// None shows while a list is open.
    pub(super) fn tips(&mut self, world: &mut World, frame: &Frame<'_>, input: &UiInput) {
        let owner = |world: &World, from: Entity| {
            std::iter::once(from)
                .chain(hierarchy::ancestors(world, from))
                .find(|&e| world.get::<UiTooltip>(e).is_some())
        };
        let delta = if input.delta.is_finite() {
            input.delta.max(0.0)
        } else {
            0.0
        };
        let mut shown = Vec::new();
        for (root, layout, pointer) in frame.roots() {
            let target = if self.open_list.is_some() {
                None
            } else {
                pointer
                    .position
                    .and_then(|at| crate::ui::element_at(world, layout, at))
                    .and_then(|hit| owner(world, hit))
                    .or_else(|| {
                        self.focused
                            .filter(|&focused| layout.rect(focused).is_some())
                            .and_then(|focused| owner(world, focused))
                    })
            };
            let state = self.state(root);
            state.tip = match (state.tip, target) {
                (Some((was, time)), Some(now)) if was == now => Some((now, time + delta)),
                (_, Some(now)) => Some((now, 0.0)),
                (_, None) => None,
            };
            let counted = state.tip.and_then(|(entity, time)| {
                let delay = world.get::<UiTooltip>(entity)?.delay;
                (time >= delay).then_some(entity)
            });
            shown.extend(counted);
        }
        for (entity, tooltip) in world.query_mut::<UiTooltip>() {
            let show = shown.contains(&entity);
            if tooltip.shown != show {
                tooltip.shown = show;
            }
        }
    }
}
