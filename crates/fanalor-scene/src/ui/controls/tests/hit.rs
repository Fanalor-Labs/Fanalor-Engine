//! Which presses the controls would take, asked before the frame's update:
//! what gives a finger to the UI rather than to a touch zone under it.

use super::*;
use crate::ui::text_field::UiTextField;
use crate::ui::{UiButton, UiDropdown, UiHidden};

/// Whether the controls would take a press at (`x`, `y`) on `SCREEN`.
fn takes(world: &World, state: &UiControls, x: f32, y: f32) -> bool {
    let layout = UiLayout::from_world(world, SCREEN);
    state.takes_press_at(world, &layout, Vec2::new(x, y))
}

#[test]
fn a_press_on_a_control_or_its_label_is_the_controls() {
    let mut world = World::new();
    let ok = button(&mut world, Vec2::new(10.0, 10.0));
    let label = world.spawn();
    world.insert(label, SceneId::new());
    world.insert(label, UiRect::stretched(0.0));
    world.insert(label, Text::new("OK"));
    hierarchy::set_parent(&mut world, label, ok).expect("parents");
    let state = UiControls::default();
    assert!(takes(&world, &state, 50.0, 30.0));
    assert!(takes(&world, &state, 10.0, 10.0), "its top-left corner");
    assert!(!takes(&world, &state, 9.0, 30.0), "a point to its left");
    assert!(!takes(&world, &state, 200.0, 200.0));
}

#[test]
fn a_panel_or_a_disabled_button_takes_no_press() {
    let mut world = World::new();
    let panel = world.spawn();
    world.insert(panel, SceneId::new());
    world.insert(panel, UiRect::stretched(0.0));
    world.insert(panel, Sprite2D::default());
    let ok = button(&mut world, Vec2::new(10.0, 10.0));
    world.get_mut::<UiButton>(ok).expect("a button").disabled = true;
    let state = UiControls::default();
    assert!(
        !takes(&world, &state, 400.0, 300.0),
        "the whole-screen panel"
    );
    assert!(!takes(&world, &state, 50.0, 30.0), "disabled");
}

#[test]
fn an_open_list_takes_a_press_anywhere() {
    let mut world = World::new();
    let choice = button(&mut world, Vec2::new(10.0, 10.0));
    world.insert(choice, UiDropdown::default());
    world.insert(choice, Text::new(""));
    let mut state = UiControls::default();
    assert!(!takes(&world, &state, 700.0, 500.0));
    click(&mut world, &mut state, 50.0, 30.0);
    assert_eq!(state.open_list(), Some(choice));
    assert!(
        takes(&world, &state, 700.0, 500.0),
        "off the list closes it"
    );
    // Closed from outside, it takes nothing off a control again.
    world
        .get_mut::<UiDropdown>(choice)
        .expect("a dropdown")
        .open = false;
    assert!(!takes(&world, &state, 700.0, 500.0));
}

#[test]
fn a_hidden_dropdown_with_its_list_open_takes_nothing_off_a_control() {
    let mut world = World::new();
    let choice = button(&mut world, Vec2::new(10.0, 10.0));
    world.insert(choice, UiDropdown::default());
    world.insert(choice, Text::new(""));
    let mut state = UiControls::default();
    click(&mut world, &mut state, 50.0, 30.0);
    assert!(takes(&world, &state, 700.0, 500.0));
    world.insert(choice, UiHidden);
    assert!(!takes(&world, &state, 700.0, 500.0), "hidden");
    world.remove::<UiHidden>(choice);
    assert!(
        takes(&world, &state, 700.0, 500.0),
        "shown again, still open"
    );
    world.despawn(choice);
    assert!(!takes(&world, &state, 700.0, 500.0), "despawned");
}

#[test]
fn a_field_typed_in_takes_a_press_anywhere_until_it_is_hidden() {
    let mut world = World::new();
    let field = button(&mut world, Vec2::new(10.0, 10.0));
    world.remove::<UiButton>(field);
    world.insert(field, UiTextField::default());
    world.insert(field, Text::new(""));
    let mut state = UiControls::default();
    assert!(!takes(&world, &state, 700.0, 500.0), "not typed in");
    state.focus(Some(field));
    assert!(
        takes(&world, &state, 700.0, 500.0),
        "off it ends the typing"
    );
    let alone = |world: &World, state: &UiControls, x: f32, y: f32| {
        let layout = UiLayout::from_world(world, SCREEN);
        state.only_typing_takes_press_at(world, &layout, Vec2::new(x, y))
    };
    assert!(alone(&world, &state, 700.0, 500.0));
    assert!(!alone(&world, &state, 50.0, 30.0), "on the field itself");
    let ok = button(&mut world, Vec2::new(400.0, 300.0));
    assert!(!alone(&world, &state, 450.0, 320.0), "on another control");
    world.despawn(ok);
    world.insert(field, UiHidden);
    assert!(!takes(&world, &state, 700.0, 500.0), "hidden");
    assert!(!alone(&world, &state, 700.0, 500.0), "nor for that");
}

#[test]
fn a_drawn_panel_blocks_a_pointer_and_text_alone_does_not() {
    let mut world = World::new();
    let panel = world.spawn();
    world.insert(panel, SceneId::new());
    world.insert(
        panel,
        UiRect::pinned(Vec2::ZERO, Vec2::new(100.0, 100.0), Vec2::splat(100.0)),
    );
    world.insert(panel, Sprite2D::default());
    let caption = world.spawn();
    world.insert(caption, SceneId::new());
    world.insert(
        caption,
        UiRect::pinned(Vec2::ZERO, Vec2::new(400.0, 100.0), Vec2::splat(100.0)),
    );
    world.insert(caption, Text::new("score"));
    button(&mut world, Vec2::new(10.0, 400.0));
    let state = UiControls::default();
    let layout = UiLayout::from_world(&world, SCREEN);
    let blocks = |x: f32, y: f32| state.blocks_pointer_at(&world, &layout, Vec2::new(x, y));
    assert!(blocks(150.0, 150.0), "the panel, which takes no press");
    assert!(!takes(&world, &state, 150.0, 150.0));
    assert!(!blocks(450.0, 150.0), "the caption");
    assert!(blocks(50.0, 420.0), "a control");
    assert!(!blocks(700.0, 500.0), "nothing");
    world.insert(panel, UiHidden);
    let layout = UiLayout::from_world(&world, SCREEN);
    assert!(
        !state.blocks_pointer_at(&world, &layout, Vec2::new(150.0, 150.0)),
        "hidden"
    );
}
