//! What a laid-out parent hands its children: its box, moved by its
//! scroll, and the clip and scroll they inherit.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;

use crate::ui::rect::Rect;
use crate::ui::scroll::UiScroll;
use super::Placed;

/// What a parent hands its children: its box, moved by its scroll if it
/// has one, and the clip and scroll they inherit.
pub(super) struct Inside {
    pub(super) parent: Placed,
    shift: Vec2,
    clip: Option<Rect>,
    scroll: Option<Entity>,
}

impl Inside {
    pub(super) fn of(world: &World, parent: Entity, placed: Placed) -> Self {
        match world.get::<UiScroll>(parent) {
            Some(scroll) => Self {
                parent: placed,
                shift: -scroll.shift(),
                clip: Some(match placed.clip {
                    Some(clip) => clip.intersection(placed.rect),
                    None => placed.rect,
                }),
                scroll: Some(parent),
            },
            None => Self {
                parent: placed,
                shift: Vec2::ZERO,
                clip: placed.clip,
                scroll: placed.scroll,
            },
        }
    }

    /// A child laid out at `rect` in the parent's unscrolled box.
    pub(super) fn place(&self, rect: Rect) -> Placed {
        Placed {
            rect: rect.translated(self.shift),
            depth: self.parent.depth + 1,
            clip: self.clip,
            scroll: self.scroll,
        }
    }
}
