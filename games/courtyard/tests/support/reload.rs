//! A game whose code is reloaded within a play, as the editor does it: the
//! value replaced by a fresh one, started, in the world the old one left.

use std::cell::Cell;
use std::rc::Rc;

use fanalor_core::{Game, Tick};
use fanalor_scene::ComponentRegistry;

/// `G`, made afresh whenever `asked` is set.
pub struct Reloads<G> {
    pub game: G,
    pub asked: Rc<Cell<bool>>,
}

impl<G: Game + Default> Game for Reloads<G> {
    fn register(&self, registry: &mut ComponentRegistry) {
        self.game.register(registry);
    }

    fn start(&mut self, tick: &mut Tick<'_>) {
        self.game.start(tick);
    }

    fn update(&mut self, tick: &mut Tick<'_>) {
        if self.asked.take() {
            self.game = G::default();
            self.game.start(tick);
        }
        self.game.update(tick);
    }

    fn fixed_update(&mut self, tick: &mut Tick<'_>) {
        self.game.fixed_update(tick);
    }

    fn late_update(&mut self, tick: &mut Tick<'_>) {
        self.game.late_update(tick);
    }
}
