//! Every [`UiRect`] resolved to a box on a screen of a given size.

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;

use super::panel3d::UiPanel3D;
use super::rect::{Rect, UiRect};
use super::root::UiRoot;
use super::stack::UiStack;
use crate::hierarchy;

mod inside;

use inside::Inside;

/// Where one element landed.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Placed {
    rect: Rect,
    /// How many UI ancestors it has.
    depth: u32,
    /// What of it may show: the overlap of every
    /// [`UiScroll`](super::scroll::UiScroll) above it.
    clip: Option<Rect>,
    /// The nearest scroll above it, whose content it is.
    scroll: Option<Entity>,
}

/// The screen box of every entity with a [`UiRect`], how many UI ancestors
/// it has, and the part of it a scroll above it lets show.
///
/// Computed once per frame for the whole world, as [`WorldTransforms2D`] is,
/// so a deep panel tree costs one walk rather than one per element per
/// question. Rebuilt from the screen size each time, which is what makes a
/// resize — a window dragged, an editor panel resized — just the next frame.
///
/// [`WorldTransforms2D`]: crate::WorldTransforms2D
#[derive(Debug, Clone, Default)]
pub struct UiLayout {
    /// Hashed with the ECS's fast hasher, as every entity-keyed map
    /// rebuilt each frame is: SipHash was a third of laying out 1k
    /// elements (stage 108).
    resolved: FastMap<Entity, Placed>,
    /// For each scroll, the box its content covers, as laid out.
    content: FastMap<Entity, Rect>,
    /// The screen it was laid out on.
    screen: Rect,
    /// Each [`UiFollow`](super::UiFollow)er's point, `None` while it is
    /// taken off the screen.
    follows: FastMap<Entity, Option<Vec2>>,
}

impl UiLayout {
    /// Resolves every `UiRect` on the screen against `screen`, in points:
    /// the HUD. An element under a [`UiPanel3D`] is the panel's
    /// ([`panel`](Self::panel)) and is not laid out here.
    ///
    /// The parent rect is the nearest ancestor that has a `UiRect`; an
    /// ancestor without one is passed over, and with none at all the parent
    /// is the screen.
    pub fn from_world(world: &World, screen: Vec2) -> Self {
        Self::of_root(world, UiRoot::Screen, screen)
    }

    /// Resolves every `UiRect` under `panel`'s [`UiPanel3D`] against a
    /// screen of the panel's `points` ([`PanelPicture::points`]): its
    /// parent rect is the nearest ancestor with a `UiRect` below the panel,
    /// else the panel. A [`UiFollow`](super::UiFollow) there is laid out
    /// as a plain rect: it follows through the screen's camera.
    ///
    /// [`PanelPicture::points`]: super::panel3d::PanelPicture::points
    pub fn panel(world: &World, panel: Entity, points: Vec2) -> Self {
        Self::of_root(world, UiRoot::Panel(panel), points)
    }

    fn of_root(world: &World, root: UiRoot, screen: Vec2) -> Self {
        let screen = Rect::screen(screen);
        let mut layout = Self {
            screen,
            ..Self::default()
        };
        let panels = super::root::has_panels(world);
        let mine = |entity: Entity| {
            !panels
                || (world.get::<UiPanel3D>(entity).is_none()
                    && super::root::root_of(world, entity) == root)
        };
        if root == UiRoot::Screen
            && world
                .components::<super::UiFollow>()
                .is_some_and(|follows| !follows.is_empty())
        {
            let follows = super::follow::Follows::new(world);
            for (entity, follow) in world.query::<super::UiFollow>() {
                if world.get::<UiRect>(entity).is_some() && mine(entity) {
                    let point = super::follow::point(world, follow, screen, &follows);
                    layout.follows.insert(entity, point);
                }
            }
        }
        for (entity, _) in world.query::<UiRect>() {
            // Placed already, by its stack: something was laid out under
            // an element only when nothing above it is hidden, so there is
            // no need to walk its ancestors again to ask.
            if layout.resolved.contains_key(&entity) || !mine(entity) {
                continue;
            }
            // A hidden element and all under it are not laid out at all.
            if super::hidden::is_hidden(world, entity) || layout.follow_hidden(world, entity) {
                continue;
            }
            layout.resolve(world, entity, screen);
        }
        layout
    }

    /// Resolves `entity` and its UI ancestors, top-down from the root.
    ///
    /// Iterative over one [`hierarchy::ancestors`] walk, never recursive: that
    /// walk is bounded by `MAX_DEPTH` and stops at a cycle, so a scene file
    /// with a pathologically deep or looping chain costs a bounded loop
    /// rather than the stack. An ancestor already resolved — by an earlier
    /// entity sharing the chain — is reused, not recomputed.
    fn resolve(&mut self, world: &World, entity: Entity, screen: Rect) {
        if self.resolved.contains_key(&entity) {
            return;
        }
        // Cut at a panel: what is above it is not this UI's.
        let mut chain: Vec<Entity> = hierarchy::ancestors(world, entity)
            .into_iter()
            .take_while(|&ancestor| world.get::<UiPanel3D>(ancestor).is_none())
            .filter(|&ancestor| world.get::<UiRect>(ancestor).is_some())
            .collect();
        chain.reverse();
        chain.push(entity);

        let mut parent: Option<(Entity, Placed)> = None;
        for link in chain {
            if let Some(&known) = self.resolved.get(&link) {
                parent = Some((link, known));
                continue;
            }
            let Some(rect) = world.get::<UiRect>(link) else {
                continue;
            };
            let follows = self.follows.get(&link).copied().flatten();
            let placed = match (follows, parent) {
                // Laid out on its point, whatever is above it; still under
                // what masks its parent.
                (Some(point), parent) => Placed {
                    rect: rect.resolve(Rect::new(point, point)),
                    depth: parent.map_or(0, |(_, outer)| outer.depth + 1),
                    clip: parent.and_then(|(_, outer)| outer.clip),
                    scroll: None,
                },
                (None, Some((above, outer))) => {
                    let inside = Inside::of(world, above, outer);
                    match self.stacked(world, above, &inside, link) {
                        Some(placed) => placed,
                        None => inside.place(rect.resolve(outer.rect)),
                    }
                }
                (None, None) => Placed {
                    rect: rect.resolve(screen),
                    depth: 0,
                    clip: None,
                    scroll: None,
                },
            };
            self.record(link, placed);
            parent = Some((link, placed));
        }
    }

    /// Where `child` goes when `parent` stacks it: the whole stack is
    /// arranged at once, every child of it recorded, since where one goes
    /// depends on all the others. `None` when `parent` is no [`UiStack`] or
    /// `child` is not its own child.
    fn stacked(
        &mut self,
        world: &World,
        parent: Entity,
        inside: &Inside,
        child: Entity,
    ) -> Option<Placed> {
        let stack = world.get::<UiStack>(parent)?;
        if hierarchy::parent_of(world, child) != Some(parent) {
            return None;
        }
        let mut found = None;
        for (entity, rect) in stack.arrange(world, parent, inside.parent.rect) {
            let placed = inside.place(rect);
            if entity == child {
                found = Some(placed);
            }
            if !self.resolved.contains_key(&entity) {
                self.record(entity, placed);
            }
        }
        found
    }

    /// Whether `entity`, or an element above it, follows a target that is
    /// off the screen.
    fn follow_hidden(&self, world: &World, entity: Entity) -> bool {
        if self.follows.is_empty() {
            return false;
        }
        let gone = |e: &Entity| matches!(self.follows.get(e), Some(None));
        gone(&entity) || hierarchy::ancestors(world, entity).iter().any(gone)
    }

    fn record(&mut self, entity: Entity, placed: Placed) {
        if let Some(scroll) = placed.scroll {
            self.content
                .entry(scroll)
                .and_modify(|bounds| *bounds = bounds.union(placed.rect))
                .or_insert(placed.rect);
        }
        self.resolved.insert(entity, placed);
    }

    /// The screen it was laid out on, in points: where a dropdown's list
    /// and a tooltip are kept.
    pub fn screen(&self) -> Rect {
        self.screen
    }

    /// The box `entity` occupies, or `None` if it has no `UiRect`.
    pub fn rect(&self, entity: Entity) -> Option<Rect> {
        self.resolved.get(&entity).map(|placed| placed.rect)
    }

    /// The part of the screen `entity` may show in: `None` when no scroll
    /// above it masks it, an empty box when one masks all of it.
    pub fn clip(&self, entity: Entity) -> Option<Rect> {
        self.resolved.get(&entity).and_then(|placed| placed.clip)
    }

    /// The box of `entity` that shows and takes the pointer: its rect, cut
    /// by its clip.
    pub fn visible(&self, entity: Entity) -> Option<Rect> {
        let placed = self.resolved.get(&entity)?;
        Some(match placed.clip {
            Some(clip) => placed.rect.intersection(clip),
            None => placed.rect,
        })
    }

    /// The nearest [`UiScroll`] whose content `entity` is.
    pub fn scroll_of(&self, entity: Entity) -> Option<Entity> {
        self.resolved.get(&entity).and_then(|placed| placed.scroll)
    }

    /// The box everything scrolled by `scroll` covers, as laid out with its
    /// current offset; `None` with nothing in it.
    pub fn content(&self, scroll: Entity) -> Option<Rect> {
        self.content.get(&scroll).copied()
    }

    /// How many UI ancestors `entity` has: 0 for one placed on the screen.
    pub fn depth(&self, entity: Entity) -> u32 {
        self.resolved.get(&entity).map_or(0, |placed| placed.depth)
    }

    /// The order screen-space elements draw and pick in: `sort_order`, then
    /// depth — so a child draws over its panel without a sort order of its
    /// own — then the entity's index.
    pub fn draw_key(&self, entity: Entity, sort_order: i32) -> (i32, u32, u32) {
        (sort_order, self.depth(entity), entity.index())
    }

    /// How many elements have a resolved rectangle.
    pub fn len(&self) -> usize {
        self.resolved.len()
    }

    /// Whether no element has a resolved rectangle.
    pub fn is_empty(&self) -> bool {
        self.resolved.is_empty()
    }
}

#[cfg(test)]
mod tests;
