//! The HUD over the box.

use super::*;
use fanalor_core::input::TouchPhase;
use fanalor_ecs::Entity;
use fanalor_scene::{Sprite2D, Text, UiButton, UiDropdown, UiRect, UiTextField};

#[test]
fn a_hud_button_over_the_box_takes_the_click() {
    let mut session = session();
    cube(session.world_mut(), Vec3::ZERO, true);
    let world = session.world_mut();
    let button = world.spawn();
    world.insert(
        button,
        UiRect::pinned(Vec2::ZERO, MIDDLE - 50.0, Vec2::splat(100.0)),
    );
    world.insert(button, Sprite2D::new([1.0; 4]));
    world.insert(button, UiButton::default());
    session.step(1, FRAME);
    let mut events = hover(&mut session, MIDDLE);
    session.input_mut().on_mouse_button(MouseButton::Left, true);
    session.step(1, FRAME);
    events.extend_from_slice(session.pointer_events_3d());
    session
        .input_mut()
        .on_mouse_button(MouseButton::Left, false);
    session.step(1, FRAME);
    events.extend_from_slice(session.pointer_events_3d());
    assert!(session.controls().clicked(button), "1 button click");
    assert!(events.is_empty(), "0 world events: {events:?}");
}

/// A control `size` points across at `at`, drawn: what each test below
/// makes into a field or a dropdown.
fn control(session: &mut Headless, at: Vec2, size: Vec2) -> Entity {
    let world = session.world_mut();
    let control = world.spawn();
    world.insert(control, UiRect::pinned(Vec2::ZERO, at, size));
    world.insert(control, Sprite2D::new([1.0; 4]));
    world.insert(control, Text::new(""));
    control
}

/// Clicks at `at` and leaves the cursor there.
fn click_at(session: &mut Headless, at: Vec2) -> Vec<PointerEvent3D> {
    let mut events = hover(session, at);
    events.extend(click(session));
    events
}

/// A dropdown (a button with a list) of three at (350, 200), 100 × 40: its list opens below it,
/// a row a box high, so its second row covers the screen's middle.
fn dropdown(session: &mut Headless) -> Entity {
    let choice = control(session, Vec2::new(350.0, 200.0), Vec2::new(100.0, 40.0));
    session.world_mut().insert(
        choice,
        UiDropdown {
            options: vec!["a".into(), "b".into(), "c".into()],
            ..UiDropdown::default()
        },
    );
    session.world_mut().insert(choice, UiButton::default());
    session.step(1, FRAME);
    click_at(session, Vec2::new(400.0, 220.0));
    assert_eq!(session.controls().open_list(), Some(choice), "opened");
    choice
}

#[test]
fn a_click_off_a_field_being_typed_in_ends_the_typing_and_picks_nothing() {
    let mut session = session();
    cube(session.world_mut(), Vec3::ZERO, true);
    let field = control(&mut session, Vec2::new(20.0, 20.0), Vec2::new(200.0, 40.0));
    session.world_mut().insert(field, UiTextField::default());
    session.step(1, FRAME);
    click_at(&mut session, Vec2::new(100.0, 40.0));
    assert_eq!(session.controls().editing(session.world()), Some(field));
    let events = click_at(&mut session, MIDDLE);
    assert_eq!(session.controls().editing(session.world()), None);
    // The press and its release are the HUD's; the hover is the world's
    // again once the field lets go.
    assert_eq!(kinds(&events), [PointerEventKind::Enter], "{events:?}");
}

#[test]
fn a_click_off_an_open_list_over_the_box_closes_it_and_picks_nothing() {
    let mut session = session();
    cube(session.world_mut(), Vec3::ZERO, true);
    let choice = control(&mut session, Vec2::new(20.0, 20.0), Vec2::new(100.0, 40.0));
    session.world_mut().insert(
        choice,
        UiDropdown {
            options: vec!["a".into(), "b".into()],
            ..UiDropdown::default()
        },
    );
    session.world_mut().insert(choice, UiButton::default());
    session.step(1, FRAME);
    click_at(&mut session, Vec2::new(70.0, 40.0));
    assert_eq!(session.controls().open_list(), Some(choice));
    let events = click_at(&mut session, MIDDLE);
    assert_eq!(session.controls().open_list(), None, "closed");
    assert_eq!(kinds(&events), [PointerEventKind::Enter], "{events:?}");
}

#[test]
fn an_option_chosen_over_the_box_is_the_lists_alone() {
    let mut session = session();
    cube(session.world_mut(), Vec3::ZERO, true);
    let choice = dropdown(&mut session);
    let events = click_at(&mut session, MIDDLE);
    let chosen = session
        .world()
        .get::<UiDropdown>(choice)
        .map(|d| d.selected);
    assert_eq!(chosen, Some(1), "the second row");
    assert_eq!(kinds(&events), [PointerEventKind::Enter], "{events:?}");
}

#[test]
fn a_drawn_panel_over_the_box_hides_it_and_a_caption_does_not() {
    let mut session = session();
    let cube = cube(session.world_mut(), Vec3::ZERO, true);
    let world = session.world_mut();
    let panel = world.spawn();
    world.insert(
        panel,
        UiRect::pinned(Vec2::ZERO, MIDDLE - 50.0, Vec2::splat(100.0)),
    );
    world.insert(panel, Sprite2D::new([0.0, 0.0, 0.0, 0.5]));
    session.step(1, FRAME);
    let mut events = hover(&mut session, MIDDLE);
    events.extend(click(&mut session));
    assert!(events.is_empty(), "the panel's: {events:?}");
    // A finger on it, which no zone and no control has, as well.
    let at = MIDDLE - Vec2::new(0.0, 20.0);
    session.input_mut().on_touch(5, TouchPhase::Started, at);
    session.step(1, FRAME);
    events.extend_from_slice(session.pointer_events_3d());
    session.input_mut().on_touch(5, TouchPhase::Ended, at);
    session.step(1, FRAME);
    events.extend_from_slice(session.pointer_events_3d());
    assert!(events.is_empty(), "the panel's: {events:?}");
    // Text alone over the box: clicked through.
    let world = session.world_mut();
    world.remove::<Sprite2D>(panel);
    world.insert(panel, Text::new("score"));
    session.step(1, FRAME);
    assert_eq!(
        kinds(session.pointer_events_3d()),
        [PointerEventKind::Enter]
    );
    let clicked = click(&mut session);
    assert_eq!(kinds(&clicked), CLICK);
    assert!(clicked.iter().all(|e| e.entity == cube));
}

#[test]
fn a_hud_button_shown_over_the_hovered_box_exits_it() {
    let mut session = session();
    let cube = cube(session.world_mut(), Vec3::ZERO, true);
    hover(&mut session, MIDDLE);
    let world = session.world_mut();
    let button = world.spawn();
    world.insert(
        button,
        UiRect::pinned(Vec2::ZERO, MIDDLE - 50.0, Vec2::splat(100.0)),
    );
    world.insert(button, UiButton::default());
    session.step(1, FRAME);
    let covered = session.pointer_events_3d().to_vec();
    assert_eq!(kinds(&covered), [PointerEventKind::Exit]);
    assert_eq!(covered[0].entity, cube);
    session.world_mut().despawn(button);
    session.step(1, FRAME);
    assert_eq!(
        kinds(session.pointer_events_3d()),
        [PointerEventKind::Enter]
    );
}

#[test]
fn the_hud_drawn_twice_as_large_covers_the_box_where_it_is_drawn() {
    // 100 points square at (150, 100), at a scale of two: 200 pixels
    // square at (300, 200), over the screen's middle.
    let app = App::default().with_update(|tick| tick.ui.set_scale(2.0));
    let mut session = session_with(app);
    cube(session.world_mut(), Vec3::ZERO, true);
    let world = session.world_mut();
    let button = world.spawn();
    world.insert(
        button,
        UiRect::pinned(Vec2::ZERO, Vec2::new(150.0, 100.0), Vec2::splat(100.0)),
    );
    world.insert(button, UiButton::default());
    session.step(2, FRAME);
    let mut events = hover(&mut session, MIDDLE);
    events.extend(click(&mut session));
    assert!(session.controls().clicked(button), "the button's click");
    assert!(events.is_empty(), "0 world events: {events:?}");
    // The box is under the middle: the button gone, it is entered.
    session.world_mut().despawn(button);
    assert_eq!(
        kinds(&hover(&mut session, MIDDLE + 1.0)),
        [PointerEventKind::Enter]
    );
}
