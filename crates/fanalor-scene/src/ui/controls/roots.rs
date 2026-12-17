//! The roots a frame's controls run on — the screen and each panel given
//! that frame — each with its layout and its own pointer: one pointer per
//! root (stage 179b). Hover, a press, its drag and a tooltip's count are
//! each root's; the focus, an open list and the theme are the controls'
//! one each, wherever they are.

use fanalor_ecs::{Entity, World};

use super::{Pointer, UiControls};
use crate::ui::layout::UiLayout;
use crate::ui::rect::Rect;
use crate::ui::root::UiRoot;
use crate::ui::UiDropdown;

/// A panel's part of a frame's input: the layout of its UI, in its
/// points ([`UiLayout::panel`]), and the pointer on it this frame —
/// [`Pointer::default`] when none is.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate
/// it is made by [`PanelInput::new`]; a struct literal does not compile
/// (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_scene::ui::PanelInput as S;
///
/// fn rebuilt(s: S<'_>) -> S<'_> {
///     S {
///         panel: s.panel,
///         layout: s.layout,
///         pointer: s.pointer,
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct PanelInput<'a> {
    /// The entity carrying the [`UiPanel3D`](crate::ui::UiPanel3D).
    pub panel: Entity,
    /// Its UI laid out on its points.
    pub layout: &'a UiLayout,
    /// The pointer on it, in its points: where a ray met its plane.
    pub pointer: Pointer,
}

impl<'a> PanelInput<'a> {
    /// `panel`'s input: its `layout` and the `pointer` on it.
    pub fn new(panel: Entity, layout: &'a UiLayout, pointer: Pointer) -> Self {
        Self {
            panel,
            layout,
            pointer,
        }
    }
}

/// One root's pointer state, kept from frame to frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RootState {
    pub(super) root: UiRoot,
    pub(super) hovered: Option<Entity>,
    pub(super) pressed: Option<Entity>,
    /// The element whose tooltip is counting, and for how long.
    pub(super) tip: Option<(Entity, f32)>,
}

impl RootState {
    fn new(root: UiRoot) -> Self {
        Self {
            root,
            hovered: None,
            pressed: None,
            tip: None,
        }
    }
}

/// A frame's roots, the screen first, each once.
pub(super) struct Frame<'a> {
    roots: Vec<(UiRoot, &'a UiLayout, Pointer)>,
}

impl<'a> Frame<'a> {
    pub(super) fn new(screen: &'a UiLayout, pointer: Pointer, panels: &[PanelInput<'a>]) -> Self {
        let mut roots = vec![(UiRoot::Screen, screen, pointer)];
        for input in panels {
            let root = UiRoot::Panel(input.panel);
            if roots.iter().all(|(known, _, _)| *known != root) {
                roots.push((root, input.layout, input.pointer));
            }
        }
        Self { roots }
    }

    /// Every root, its layout and its pointer.
    pub(super) fn roots(&self) -> impl Iterator<Item = (UiRoot, &'a UiLayout, Pointer)> + '_ {
        self.roots.iter().copied()
    }

    /// Whether `root` runs this frame.
    pub(super) fn has(&self, root: UiRoot) -> bool {
        self.roots.iter().any(|(known, _, _)| *known == root)
    }

    /// The screen's layout.
    pub(super) fn screen(&self) -> &'a UiLayout {
        self.roots[0].1
    }

    /// The root `entity` is laid out on this frame, its layout and its
    /// pointer; `None` when no root of the frame lays it out.
    pub(super) fn root_with(&self, entity: Entity) -> Option<(UiRoot, &'a UiLayout, Pointer)> {
        self.roots()
            .find(|(_, layout, _)| layout.rect(entity).is_some())
    }

    /// The layout `entity` is laid out in this frame.
    pub(super) fn layout_of(&self, entity: Entity) -> Option<&'a UiLayout> {
        self.root_with(entity).map(|(_, layout, _)| layout)
    }

    /// The layout of `root`, if it runs this frame.
    pub(super) fn layout_of_root(&self, root: UiRoot) -> Option<&'a UiLayout> {
        self.roots()
            .find(|(known, _, _)| *known == root)
            .map(|(_, layout, _)| layout)
    }

    /// `entity`'s box, in its root's points.
    pub(super) fn rect(&self, entity: Entity) -> Option<Rect> {
        self.layout_of(entity)
            .and_then(|layout| layout.rect(entity))
    }

    /// Whether any root's pointer went down this frame.
    pub(super) fn any_press(&self) -> bool {
        self.roots().any(|(_, _, pointer)| pointer.went_down)
    }
}

impl UiControls {
    /// `root`'s pointer state, made the first time it is asked for.
    pub(super) fn state(&mut self, root: UiRoot) -> &mut RootState {
        match self.roots.iter().position(|state| state.root == root) {
            Some(index) => &mut self.roots[index],
            None => {
                self.roots.push(RootState::new(root));
                let last = self.roots.len() - 1;
                &mut self.roots[last]
            }
        }
    }

    /// Lets go of the roots `frame` does not run — their pointers are
    /// gone — and of what each kept that is gone or no longer usable.
    pub(super) fn keep_live(&mut self, world: &mut World, frame: &Frame<'_>) {
        self.roots.retain(|state| frame.has(state.root));
        for state in &mut self.roots {
            let Some(layout) = frame.layout_of_root(state.root) else {
                continue;
            };
            for slot in [&mut state.hovered, &mut state.pressed] {
                if slot
                    .is_some_and(|e| !world.is_alive(e) || !super::focus::usable(world, layout, e))
                {
                    *slot = None;
                }
            }
        }
        let live = |e: Entity| {
            world.is_alive(e)
                && frame
                    .layout_of(e)
                    .is_some_and(|layout| super::focus::usable(world, layout, e))
        };
        if self.focused.is_some_and(|e| !live(e)) {
            self.focused = None;
        }
        if let Some(owner) = self.open_list.filter(|&e| !live(e)) {
            self.close_list(world, owner);
        }
    }

    /// Forgets the open list of `owner` and closes it: a list whose
    /// dropdown left the frame — its panel made a sign, or no longer
    /// drawn — is not left drawn open with nothing to close it.
    pub(super) fn close_list(&mut self, world: &mut World, owner: Entity) {
        self.open_list = None;
        if let Some(dropdown) = world.get_mut::<UiDropdown>(owner) {
            dropdown.open = false;
        }
    }

    /// The control `root`'s pointer holds down, if any — a panel's slider
    /// being dragged: the loop keeps that pointer on the panel, wherever
    /// it goes, until it lets go (Unity's and Godot's pointer capture).
    pub fn held_on(&self, root: UiRoot) -> Option<Entity> {
        self.roots
            .iter()
            .find(|state| state.root == root)
            .and_then(|state| state.pressed)
    }

    /// Every root the controls keep a pointer's state for — something
    /// hovered, held or a tooltip counting on it: a loop that lays out
    /// only the panels a pointer is on gives these their layout too, so
    /// what they keep is let go of by the rules, not by a frame missed.
    pub fn roots(&self) -> impl Iterator<Item = UiRoot> + '_ {
        self.roots
            .iter()
            .filter(|state| {
                state.hovered.is_some() || state.pressed.is_some() || state.tip.is_some()
            })
            .map(|state| state.root)
    }
}
