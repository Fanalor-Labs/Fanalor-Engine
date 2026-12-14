//! Fingers and the UI through whole frames (`App::advance`): a touch
//! zone's finger never hovers, presses or lets go of a control, wherever it
//! slides; a finger down on a control is the UI's, not a zone's under it;
//! one down in no zone is the pointer, as it always was.

use fanalor_render::glam::Vec2;
use fanalor_scene::{Sprite2D, UiButton, UiRect};

use crate::input::{ActionMap, Binding, TouchDir, TouchPhase, TouchZone};
use crate::App;

mod edges;

const FRAME: f32 = 1.0 / 60.0;

/// 1280 × 720 pixels, one a point: the left half is 0..640 px.
const SCREEN: Vec2 = Vec2::new(1280.0, 720.0);

/// On the left half's stick, off every button.
const STICK: Vec2 = Vec2::new(400.0, 400.0);
/// On the button in the left half, 16..216 px square.
const ON_LEFT_BUTTON: Vec2 = Vec2::new(100.0, 100.0);
/// On the button in the right half, 1000..1200 × 16..216 px, in no zone.
const ON_RIGHT_BUTTON: Vec2 = Vec2::new(1100.0, 100.0);

/// The left half a stick.
fn map() -> ActionMap {
    let mut map = ActionMap::new();
    map.bind(
        "move_left",
        Binding::Touch(TouchZone::LeftHalf, TouchDir::Left),
    );
    map.bind("move_up", Binding::Touch(TouchZone::LeftHalf, TouchDir::Up));
    map
}

struct Game {
    app: App,
    /// The button over the stick's half.
    left: fanalor_ecs::Entity,
    /// The button in no zone.
    right: fanalor_ecs::Entity,
    /// Clicks of `left` and of `right` so far.
    clicks: [u32; 2],
    /// Frames either button was hovered in.
    hovered: [u32; 2],
}

fn button(app: &mut App, offset: Vec2) -> fanalor_ecs::Entity {
    let button = app.world.spawn();
    app.world.insert(
        button,
        UiRect::pinned(Vec2::ZERO, offset, Vec2::splat(200.0)),
    );
    app.world.insert(button, Sprite2D::new([1.0; 4]));
    app.world.insert(button, UiButton::default());
    button
}

impl Game {
    fn new(map: ActionMap) -> Self {
        let mut app = App {
            headless_screen: Some(SCREEN),
            actions: map,
            ..App::default()
        };
        let left = button(&mut app, Vec2::splat(16.0));
        let right = button(&mut app, Vec2::new(1000.0, 16.0));
        // A frame with no finger first: the screen's size is set in it,
        // which would re-place a finger already down (170a).
        app.advance(FRAME);
        app.input.end_frame();
        Self {
            app,
            left,
            right,
            clicks: [0; 2],
            hovered: [0; 2],
        }
    }

    fn touch(&mut self, id: u64, phase: TouchPhase, at: Vec2) -> &mut Self {
        self.app.input.on_touch(id, phase, at);
        self
    }

    /// One frame, counting what it clicked and hovered.
    fn frame(&mut self) -> &mut Self {
        self.app.advance(FRAME);
        assert_eq!(self.app.hud.scale(), 1.0, "one pixel a point");
        let controls = &self.app.ui_controls;
        for (i, button) in [self.left, self.right].into_iter().enumerate() {
            self.clicks[i] += u32::from(controls.clicked(button));
            self.hovered[i] += u32::from(controls.hovered(button));
        }
        self
    }

    fn end(&mut self) {
        self.app.input.end_frame();
    }

    fn steer(&self) -> f32 {
        self.app.input.action("move_left").strength()
    }
}

#[test]
fn a_sticks_finger_slid_over_a_button_and_lifted_presses_nothing() {
    for lift in [TouchPhase::Ended, TouchPhase::Cancelled] {
        let mut game = Game::new(map());
        game.touch(1, TouchPhase::Started, STICK).frame().end();
        game.touch(1, TouchPhase::Moved, Vec2::new(250.0, 250.0))
            .frame()
            .end();
        assert!(game.steer() > 0.0, "{lift:?}: it steers");
        game.touch(1, TouchPhase::Moved, ON_LEFT_BUTTON)
            .frame()
            .end();
        game.frame().end();
        game.touch(1, lift, ON_LEFT_BUTTON).frame().end();
        game.frame().end();
        assert_eq!(game.clicks, [0, 0], "{lift:?}");
        assert_eq!(game.hovered, [0, 0], "{lift:?}: never hovered");
    }
}

#[test]
fn a_second_finger_taps_a_button_while_the_stick_is_held_once() {
    let mut game = Game::new(map());
    game.touch(1, TouchPhase::Started, STICK).frame().end();
    game.touch(1, TouchPhase::Moved, Vec2::new(250.0, 400.0))
        .frame()
        .end();
    game.touch(2, TouchPhase::Started, ON_RIGHT_BUTTON)
        .frame()
        .end();
    assert_eq!(game.hovered, [0, 1], "the tapping finger hovers");
    game.touch(2, TouchPhase::Ended, ON_RIGHT_BUTTON)
        .frame()
        .end();
    assert_eq!(game.clicks, [0, 1]);
    assert!(game.steer() > 0.0, "the stick still steers");
    // The tapping finger gone, the stick's slides over the other button
    // and lifts there: no second click, no hover.
    game.touch(1, TouchPhase::Moved, ON_LEFT_BUTTON)
        .frame()
        .end();
    game.touch(1, TouchPhase::Ended, ON_LEFT_BUTTON)
        .frame()
        .end();
    game.frame().end();
    assert_eq!(game.clicks, [0, 1], "exactly once");
    assert_eq!(game.hovered, [0, 2], "the right one's two frames only");
}

#[test]
fn a_finger_down_in_no_zone_still_presses() {
    let mut game = Game::new(map());
    game.touch(4, TouchPhase::Started, ON_RIGHT_BUTTON)
        .frame()
        .end();
    game.touch(4, TouchPhase::Ended, ON_RIGHT_BUTTON)
        .frame()
        .end();
    assert_eq!(game.clicks, [0, 1]);
    // And with a map that binds no touch at all, on either button.
    let mut game = Game::new(ActionMap::new());
    for at in [ON_LEFT_BUTTON, ON_RIGHT_BUTTON] {
        game.touch(4, TouchPhase::Started, at).frame().end();
        game.touch(4, TouchPhase::Ended, at).frame().end();
    }
    assert_eq!(game.clicks, [1, 1]);
}

#[test]
fn a_finger_down_on_a_button_over_a_zone_is_the_buttons_not_the_zones() {
    // A tap anywhere a jump too: `Anywhere` is the larger, so the stick's
    // half keeps its own fingers.
    let mut anywhere = map();
    anywhere.bind("jump", Binding::Touch(TouchZone::Anywhere, TouchDir::Hold));
    let mut game = Game::new(anywhere);
    game.touch(1, TouchPhase::Started, ON_LEFT_BUTTON).frame();
    let jumped = game.app.input.action("jump").pressed();
    game.end();
    // Slid a stick's radius and more to the left, still on the button.
    game.touch(1, TouchPhase::Moved, Vec2::new(20.0, 100.0))
        .frame()
        .end();
    assert_eq!(game.steer(), 0.0, "the button's, not the stick's");
    assert!(!jumped, "nor a tap anywhere's");
    game.touch(1, TouchPhase::Ended, Vec2::new(20.0, 100.0))
        .frame()
        .end();
    assert_eq!(game.clicks, [1, 0]);
    // Down beside it, the same finger path is the stick's and the jump's.
    game.touch(2, TouchPhase::Started, Vec2::new(300.0, 100.0))
        .frame();
    assert!(
        !game.app.input.action("jump").pressed(),
        "the half is smaller"
    );
    game.end();
    game.touch(2, TouchPhase::Moved, Vec2::new(20.0, 100.0))
        .frame()
        .end();
    assert_eq!(game.steer(), 1.0);
    game.touch(2, TouchPhase::Ended, ON_LEFT_BUTTON)
        .frame()
        .end();
    assert_eq!(game.clicks, [1, 0]);
}

#[test]
fn a_finger_in_a_zone_stays_the_zones_through_a_resize_and_a_new_map() {
    let mut game = Game::new(map());
    game.touch(1, TouchPhase::Started, STICK).frame().end();
    // Turned to portrait mid-touch, then a map with no zones.
    game.app.headless_screen = Some(Vec2::new(720.0, 1280.0));
    game.touch(1, TouchPhase::Moved, STICK).frame().end();
    game.app.actions = ActionMap::new();
    game.touch(1, TouchPhase::Moved, ON_LEFT_BUTTON)
        .frame()
        .end();
    game.touch(1, TouchPhase::Ended, ON_LEFT_BUTTON)
        .frame()
        .end();
    assert_eq!(game.clicks, [0, 0]);
    assert_eq!(game.hovered, [0, 0]);
    // The next finger, on that map, is the pointer.
    game.touch(2, TouchPhase::Started, ON_LEFT_BUTTON)
        .frame()
        .end();
    game.touch(2, TouchPhase::Ended, ON_LEFT_BUTTON)
        .frame()
        .end();
    assert_eq!(game.clicks, [1, 0]);
}

#[test]
fn the_pointer_finger_lifting_leaves_a_held_stick_pressing_nothing() {
    let mut game = Game::new(map());
    // The pointer down first, in no zone, then the stick.
    game.touch(5, TouchPhase::Started, Vec2::new(900.0, 600.0))
        .frame()
        .end();
    game.touch(1, TouchPhase::Started, STICK).frame().end();
    game.touch(5, TouchPhase::Ended, Vec2::new(900.0, 600.0))
        .frame()
        .end();
    game.touch(1, TouchPhase::Moved, ON_LEFT_BUTTON)
        .frame()
        .end();
    game.touch(1, TouchPhase::Ended, ON_LEFT_BUTTON)
        .frame()
        .end();
    assert_eq!(game.clicks, [0, 0]);
    assert_eq!(game.hovered, [0, 0]);
}
