//! `tick.ui.screen()`: a game places a HUD by the screen's size in points,
//! and it lands there — read back by a click in pixels, and against a text
//! measured in the same unit (d168).

use std::cell::Cell;
use std::rc::Rc;

use fanalor_core::{App, Game, Headless, MouseButton, Tick};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Sprite2D, Text, UiButton, UiLayout, UiRect};

const FRAME: f32 = 1.0 / 60.0;

/// Holds a 40-point button in the screen's bottom-right corner by hand:
/// from the top-left, by the size it reads, every frame.
struct Corner {
    button: Option<Entity>,
    hud_size: f32,
    clicked: Rc<Cell<bool>>,
    /// The screen in points and the pixels a point, as last read.
    read: Rc<Cell<(Vec2, f32)>>,
}

impl Game for Corner {
    fn update(&mut self, tick: &mut Tick<'_>) {
        tick.ui.set_scale(self.hud_size);
        let screen = tick.ui.screen();
        self.read.set((screen, tick.ui.pixels_per_point()));
        let world = &mut *tick.world;
        let button = *self.button.get_or_insert_with(|| {
            let button = world.spawn();
            world.insert(button, Sprite2D::new([1.0; 4]));
            world.insert(button, UiButton::default());
            button
        });
        let size = Vec2::splat(40.0);
        world.insert(button, UiRect::pinned(Vec2::ZERO, screen - size, size));
        if tick.ui.clicked(button) {
            self.clicked.set(true);
        }
    }
}

/// Whether the corner's button takes a click `inset` pixels in from the
/// bottom-right of a screen of `size` pixels, and what the game read.
fn clicks(size: Vec2, hud_size: f32, inset: f32) -> (bool, Vec2, f32) {
    let clicked = Rc::new(Cell::new(false));
    let read = Rc::new(Cell::new((Vec2::ZERO, 0.0)));
    let mut session = Headless::new(App::default().with_game(Corner {
        button: None,
        hud_size,
        clicked: clicked.clone(),
        read: read.clone(),
    }))
    .with_screen(size);
    // The scale it sets is the next frame's, and the rect the one after's.
    session.step(3, FRAME);
    session.input_mut().on_cursor_moved(size - inset);
    for down in [true, false] {
        session.input_mut().on_mouse_button(MouseButton::Left, down);
        session.step(1, FRAME);
    }
    session.step(1, FRAME);
    let (screen, ppp) = read.get();
    (clicked.get(), screen, ppp)
}

#[test]
fn what_is_placed_by_the_screen_s_points_is_where_they_say() {
    for size in [
        Vec2::new(1280.0, 720.0),
        Vec2::new(700.0, 390.0),
        Vec2::new(360.0, 203.0),
        Vec2::new(390.0, 844.0),
    ] {
        for hud_size in [0.75, 1.0, 1.5] {
            let (_, screen, ppp) = clicks(size, hud_size, 1.0);
            let at = format!("{size} at {hud_size}: {screen} points of {ppp} pixels");
            assert!((screen * ppp - size).abs().max_element() < 0.01, "{at}");
            // Just inside the button's far and near corners, and just
            // outside the near one.
            assert!(clicks(size, hud_size, 1.0).0, "{at}: far corner");
            assert!(clicks(size, hud_size, 40.0 * ppp - 1.0).0, "{at}: near");
            assert!(!clicks(size, hud_size, 40.0 * ppp + 1.0).0, "{at}: past");
        }
    }
}

#[test]
fn a_share_of_the_screen_and_a_text_s_width_are_in_one_unit() {
    // Two names a tenth of the screen apart: whether they touch does not
    // depend on how many pixels a point is, only on how many points fit.
    let touch = |size: Vec2, hud_size: f32| {
        let touch = Rc::new(Cell::new(None));
        let seen = touch.clone();
        let app = App::default().with_update(move |tick| {
            tick.ui.set_scale(hud_size);
            let name = Text {
                size: 16.0,
                ..Text::new("Northern Harbour")
            };
            let wide = tick.measure_text(&name, None).size.x;
            seen.set(Some(wide > 0.1 * tick.ui.screen().x));
        });
        Headless::new(app).with_screen(size).step(2, FRAME);
        touch.get().expect("a tick ran")
    };
    // About 130 points of name; 128 points of a desktop's 1280, 256 of a
    // screen twice as wide, and 128 again with the HUD twice as big.
    let small = Vec2::new(1280.0, 720.0);
    assert!(!touch(small * 2.0, 1.0));
    assert_eq!(touch(small * 2.0, 2.0), touch(small, 1.0));
    assert!(touch(small, 1.5));
}

#[test]
fn the_engine_s_layout_at_that_size_is_where_an_element_lands() {
    let read = Rc::new(Cell::new(None));
    let seen = read.clone();
    let app = App::default().with_update(move |tick| {
        // In the middle of the screen, moved there by this very tick.
        let panel = tick.world.spawn();
        let size = Vec2::new(200.0, 100.0);
        tick.world
            .insert(panel, UiRect::pinned(Vec2::splat(0.5), Vec2::ZERO, size));
        let layout = UiLayout::from_world(tick.world, tick.ui.screen());
        seen.set(layout.rect(panel));
    });
    Headless::new(app)
        .with_screen(Vec2::new(700.0, 390.0))
        .step(1, FRAME);
    // A phone's 540 points tall, 969.2 across.
    let rect = read.get().expect("laid out");
    let middle = (rect.min + rect.max) / 2.0;
    assert!(
        (middle - Vec2::new(700.0 * 540.0 / 390.0, 540.0) / 2.0)
            .abs()
            .max_element()
            < 0.01,
        "{middle}"
    );
    assert!((rect.max - rect.min - Vec2::new(200.0, 100.0)).length() < 0.01);
}

#[test]
fn with_no_screen_it_is_zero_and_a_point_is_a_pixel() {
    let read = Rc::new(Cell::new((Vec2::ONE, 0.0)));
    let seen = read.clone();
    let app = App::default()
        .with_update(move |tick| seen.set((tick.ui.screen(), tick.ui.pixels_per_point())));
    // A dedicated server's session: none is given.
    let mut session = Headless::new(app);
    session.step(1, FRAME);
    assert_eq!(read.get(), (Vec2::ZERO, 1.0));
    // One of no area, or that is no number, is none either.
    for size in [Vec2::ZERO, Vec2::splat(f32::NAN), Vec2::splat(-3.0)] {
        session = session.with_screen(size);
        read.set((Vec2::ONE, 0.0));
        session.step(1, FRAME);
        assert_eq!(read.get(), (Vec2::ZERO, 1.0), "{size}");
    }
    let mut session = session.with_screen(Vec2::new(1280.0, 720.0));
    session.step(1, FRAME);
    assert_eq!(read.get(), (Vec2::new(1280.0, 720.0), 1.0));
}
