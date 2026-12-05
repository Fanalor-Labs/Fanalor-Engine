//! What a game's tick may do with the player's controls beyond rebinding
//! them: keep them for the next run, and go back to the game's own.

use super::Tick;
use crate::input::{ActionMap, MapError};

impl Tick<'_> {
    /// Keeps the controls as the player has rebound them, for every run
    /// after this one: what differs from the game's own map, in the
    /// player's folder — a file natively, `localStorage` in a browser. The
    /// loop lays them over the map when the game next starts.
    pub fn save_controls(&mut self) -> Result<(), MapError> {
        self.actions.save_player(self.default_actions, self.saves)
    }

    /// Puts every action back to the game's own bindings, from the next
    /// frame on. Not kept until [`save_controls`](Self::save_controls).
    pub fn reset_controls(&mut self) {
        self.actions.clone_from(self.default_actions);
    }

    /// The game's own bindings, before the player rebound anything: what an
    /// options screen shows as the default.
    pub fn default_controls(&self) -> &ActionMap {
        self.default_actions
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use fanalor_render::glam::Vec2;

    use crate::input::{ActionMap, Binding, Direction, MouseAxis};
    use crate::{App, Headless, KeyCode};

    const FRAME: f32 = 1.0 / 60.0;

    fn map() -> ActionMap {
        let mut map = ActionMap::new();
        map.bind("jump", Binding::Key(KeyCode::Space));
        map.bind("fire", Binding::Key(KeyCode::KeyF));
        map
    }

    /// A game that rebinds jump to the first key pressed after F1, saves
    /// when asked, and says whether jump is held.
    fn game(dir: &std::path::Path, held: Rc<Cell<bool>>) -> Headless {
        let mut rebinding = false;
        let app = App::default()
            .with_actions(map())
            .with_save_dir(dir)
            .with_update(move |tick| {
                if rebinding {
                    if let Some(binding) = tick.input.pressed_binding() {
                        tick.actions.rebind("jump", 0, binding);
                        if let Err(e) = tick.save_controls() {
                            panic!("the controls did not save: {e}");
                        }
                        rebinding = false;
                    }
                } else if tick.input.was_key_pressed(KeyCode::F1) {
                    rebinding = true;
                }
                held.set(tick.input.action("jump").is_held());
            });
        Headless::new(app)
    }

    fn tap(session: &mut Headless, key: KeyCode) {
        session.input_mut().on_key(key, true, false);
        session.step(1, FRAME);
        session.input_mut().on_key(key, false, false);
        session.step(1, FRAME);
    }

    #[test]
    fn a_rebound_key_drives_its_action_in_the_next_run() {
        let scratch = fanalor_testkit::scratch_root();
        let dir = scratch.join("user");
        let held = Rc::new(Cell::new(false));
        let mut first = game(&dir, held.clone());
        tap(&mut first, KeyCode::F1);
        tap(&mut first, KeyCode::KeyJ);
        assert_eq!(
            first.into_app().actions().bindings("jump"),
            &[Binding::Key(KeyCode::KeyJ)]
        );

        // A new session: the game's own map, and the player's over it.
        let mut second = game(&dir, held.clone());
        second.input_mut().on_key(KeyCode::KeyJ, true, false);
        second.step(1, FRAME);
        assert!(held.get(), "J is jump in the next run");
        second.input_mut().on_key(KeyCode::KeyJ, false, false);
        second.input_mut().on_key(KeyCode::Space, true, false);
        second.step(1, FRAME);
        assert!(!held.get(), "and Space no longer is");
        let app = second.into_app();
        assert_eq!(app.default_actions(), &map(), "the defaults are the game's");
        assert_eq!(
            app.actions().bindings("fire"),
            &[Binding::Key(KeyCode::KeyF)]
        );
    }

    #[test]
    fn a_reset_saved_leaves_no_controls_behind() {
        let scratch = fanalor_testkit::scratch_root();
        let dir = scratch.join("user");
        let app = App::default()
            .with_actions(map())
            .with_save_dir(&dir)
            .with_update(|tick| {
                tick.actions.rebind("jump", 0, Binding::Key(KeyCode::KeyJ));
                tick.reset_controls();
                assert_eq!(tick.actions, tick.default_controls());
                if let Err(e) = tick.save_controls() {
                    panic!("the controls did not save: {e}");
                }
            });
        let mut session = Headless::new(app);
        session.step(1, FRAME);
        let saves = crate::Saves::in_dir(&dir);
        assert_eq!(ActionMap::load_player(&saves).expect("reads"), None);
    }

    /// Looking up by the mouse at the game's sensitivity, and an inverted,
    /// more sensitive look after the player changes it.
    fn look_map() -> ActionMap {
        let mut map = ActionMap::new();
        map.bind("look_up", look(Direction::Positive, 0.001));
        map.bind("look_down", look(Direction::Negative, 0.001));
        map
    }

    fn look(direction: Direction, scale: f32) -> Binding {
        Binding::MouseMotion {
            axis: MouseAxis::Y,
            direction,
            scale,
        }
    }

    /// A game that inverts its look and doubles its sensitivity on F2 and
    /// saves, and reads how far it looks up each frame.
    fn look_game(dir: &std::path::Path, up: Rc<Cell<f32>>) -> Headless {
        let app = App::default()
            .with_actions(look_map())
            .with_save_dir(dir)
            .with_update(move |tick| {
                if tick.input.was_key_pressed(KeyCode::F2) {
                    tick.actions
                        .assign("look_up", look(Direction::Negative, 0.002));
                    tick.actions
                        .assign("look_down", look(Direction::Positive, 0.002));
                    if let Err(e) = tick.save_controls() {
                        panic!("the controls did not save: {e}");
                    }
                }
                up.set(tick.input.action_axis("look_down", "look_up"));
            });
        Headless::new(app)
    }

    #[test]
    fn a_mouse_axis_rebound_and_saved_drives_look_in_the_next_run() {
        let scratch = fanalor_testkit::scratch_root();
        let dir = scratch.join("user");
        let up = Rc::new(Cell::new(0.0));
        // The mouse pushed away: platform y runs down. 6 counts in 1/60 s is
        // 360 counts a second.
        let push = |session: &mut Headless| {
            session.input_mut().on_mouse_motion(Vec2::new(0.0, -6.0));
            session.step(1, FRAME);
        };
        let mut first = look_game(&dir, up.clone());
        push(&mut first);
        assert!(
            (up.get() - 0.36).abs() < 1e-4,
            "the game's look: {}",
            up.get()
        );
        tap(&mut first, KeyCode::F2);

        let mut second = look_game(&dir, up.clone());
        push(&mut second);
        assert!(
            (up.get() + 0.72).abs() < 1e-4,
            "inverted and twice as sensitive in the next run: {}",
            up.get()
        );
        let saves = crate::Saves::in_dir(&dir);
        let saved = ActionMap::load_player(&saves)
            .expect("reads")
            .expect("saved");
        assert_eq!(
            saved.bindings("look_up"),
            &[look(Direction::Negative, 0.002)]
        );
    }
}
