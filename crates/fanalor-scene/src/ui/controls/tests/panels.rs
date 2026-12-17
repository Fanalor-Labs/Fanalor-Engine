//! Panels as roots of their own (stage 179b): each with its own pointer,
//! the focus and an open list one wherever they are.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;

use super::{at, button, SCREEN};
use crate::ui::controls::{PanelInput, Pointer, UiControls, UiInput};
use crate::ui::{
    TextInput, UiButton, UiDropdown, UiLayout, UiPanel3D, UiRoot, UiSlider, UiTextField,
};
use crate::{hierarchy, SceneId, Sprite2D, Text, Transform3D, UiRect};

/// A 1 × 0.5 m panel: 400 × 200 points.
const POINTS: Vec2 = Vec2::new(400.0, 200.0);

fn panel(world: &mut World) -> Entity {
    let panel = world.spawn();
    world.insert(panel, SceneId::new());
    world.insert(panel, Transform3D::default());
    world.insert(panel, UiPanel3D::default());
    panel
}

/// A 100 × 40 button at `at` on `panel`.
fn button_on(world: &mut World, panel: Entity, at: Vec2) -> Entity {
    let e = button(world, at);
    hierarchy::set_parent(world, e, panel).expect("parents");
    e
}

/// One frame: the screen with `screen`'s pointer, and each of `panels`
/// with its own.
fn frame(
    world: &mut World,
    state: &mut UiControls,
    screen: Pointer,
    panels: &[(Entity, Pointer)],
    text: TextInput,
) {
    let hud = UiLayout::from_world(world, SCREEN);
    let layouts: Vec<UiLayout> = panels
        .iter()
        .map(|(panel, _)| UiLayout::panel(world, *panel, POINTS))
        .collect();
    let inputs: Vec<PanelInput<'_>> = panels
        .iter()
        .zip(&layouts)
        .map(|((panel, pointer), layout)| PanelInput::new(*panel, layout, *pointer))
        .collect();
    let input = UiInput {
        pointer: screen,
        text,
        ..UiInput::default()
    };
    state.update_with_panels(world, &hud, &inputs, None, &input);
}

fn over(x: f32, y: f32) -> Pointer {
    Pointer {
        position: at(x, y),
        ..Pointer::default()
    }
}

fn down(x: f32, y: f32) -> Pointer {
    Pointer {
        went_down: true,
        ..over(x, y)
    }
}

fn up(x: f32, y: f32) -> Pointer {
    Pointer {
        went_up: true,
        ..over(x, y)
    }
}

/// A click on `panel` at `(x, y)` in its points, the screen's pointer
/// seeing the same press at `screen` (one mouse) — on nothing of the HUD.
fn click_on(world: &mut World, state: &mut UiControls, panel: Entity, x: f32, y: f32) {
    let screen = Vec2::new(700.0, 500.0);
    for (on_screen, on_panel) in [
        (down(screen.x, screen.y), down(x, y)),
        (up(screen.x, screen.y), up(x, y)),
    ] {
        frame(
            world,
            state,
            on_screen,
            &[(panel, on_panel)],
            TextInput::default(),
        );
    }
}

#[test]
fn a_panels_button_is_hovered_and_clicked_by_the_pointer_on_it() {
    let mut world = World::new();
    let panel = panel(&mut world);
    let open = button_on(&mut world, panel, Vec2::new(150.0, 80.0));
    // The same place on the screen holds nothing: the panel's own points.
    let hud = button(&mut world, Vec2::new(150.0, 80.0));
    let mut state = UiControls::default();
    frame(
        &mut world,
        &mut state,
        Pointer::default(),
        &[(panel, over(200.0, 100.0))],
        TextInput::default(),
    );
    assert!(state.hovered(open), "hovered within a frame");
    assert!(!state.hovered(hud), "the screen's button is not");
    assert_eq!(state.roots().collect::<Vec<_>>(), [UiRoot::Panel(panel)]);
    click_on(&mut world, &mut state, panel, 200.0, 100.0);
    assert!(state.clicked(open), "1 click");
    assert!(!state.clicked(hud));
    // A button on a panel keeps no keyboard focus — the arrows and Enter
    // would press it from across the room — and a press on it takes the
    // focus off the HUD's.
    assert_eq!(state.focused(), None, "a panel's button keeps no focus");
    state.focus(Some(hud));
    click_on(&mut world, &mut state, panel, 200.0, 100.0);
    assert_eq!(state.focused(), None, "taken off the HUD's");
    assert!(!state.took_press(), "the release's frame pressed nothing");
}

#[test]
fn each_root_hovers_by_its_own_pointer() {
    let mut world = World::new();
    let panel = panel(&mut world);
    let on_panel = button_on(&mut world, panel, Vec2::new(0.0, 0.0));
    let hud = button(&mut world, Vec2::new(300.0, 300.0));
    let mut state = UiControls::default();
    frame(
        &mut world,
        &mut state,
        over(350.0, 320.0),
        &[(panel, over(50.0, 20.0))],
        TextInput::default(),
    );
    assert!(
        state.hovered(hud) && state.hovered(on_panel),
        "both at once"
    );
    // The panel not given: its pointer is gone, its hover let go of.
    frame(
        &mut world,
        &mut state,
        over(350.0, 320.0),
        &[],
        TextInput::default(),
    );
    assert!(state.hovered(hud) && !state.hovered(on_panel));
    let face = world.get::<Sprite2D>(on_panel).map(|s| s.color);
    assert_eq!(face, Some(UiButton::default().normal), "its face at rest");
}

#[test]
fn a_held_press_on_a_panel_drags_its_slider_past_the_end_and_clicks_nothing_else() {
    let mut world = World::new();
    let panel = panel(&mut world);
    let bar = world.spawn();
    world.insert(bar, SceneId::new());
    world.insert(
        bar,
        UiRect::pinned(Vec2::ZERO, Vec2::new(50.0, 80.0), Vec2::new(300.0, 40.0)),
    );
    world.insert(bar, UiSlider::default());
    hierarchy::set_parent(&mut world, bar, panel).expect("parents");
    let mut state = UiControls::default();
    frame(
        &mut world,
        &mut state,
        Pointer::default(),
        &[(panel, down(60.0, 100.0))],
        TextInput::default(),
    );
    assert_eq!(state.held_on(UiRoot::Panel(panel)), Some(bar));
    // Off the panel's edge: where the ray met its plane, past its points.
    frame(
        &mut world,
        &mut state,
        Pointer::default(),
        &[(panel, over(470.0, 130.0))],
        TextInput::default(),
    );
    frame(
        &mut world,
        &mut state,
        Pointer::default(),
        &[(panel, up(470.0, 130.0))],
        TextInput::default(),
    );
    let value = world.get::<UiSlider>(bar).map(|s| s.value);
    assert!(value.is_some_and(|v| (v - 1.0).abs() <= 0.01), "{value:?}");
    assert_eq!(state.held_on(UiRoot::Panel(panel)), None, "let go");
}

#[test]
fn a_panels_field_takes_the_keyboard_and_a_press_off_it_ends_the_typing() {
    let mut world = World::new();
    let panel = panel(&mut world);
    let field = button_on(&mut world, panel, Vec2::new(20.0, 20.0));
    world.remove::<UiButton>(field);
    world.insert(field, Text::new(""));
    world.insert(field, crate::ui::UiTextField::default());
    let mut state = UiControls::default();
    click_on(&mut world, &mut state, panel, 50.0, 40.0);
    assert_eq!(state.editing(&world), Some(field));
    let typed = TextInput {
        typed: "abc".into(),
        ..TextInput::default()
    };
    frame(
        &mut world,
        &mut state,
        Pointer::default(),
        &[(panel, Pointer::default())],
        typed,
    );
    let text = world
        .get::<crate::ui::UiTextField>(field)
        .map(|f| f.text.clone());
    assert_eq!(text.as_deref(), Some("abc"));
    // The focus is on the panel: given again with no pointer on it, it
    // keeps it; a press on the screen, off every control, ends it.
    frame(
        &mut world,
        &mut state,
        down(600.0, 500.0),
        &[(panel, Pointer::default())],
        TextInput::default(),
    );
    assert_eq!(state.editing(&world), None, "a click off it ends typing");
}

#[test]
fn a_panels_list_stays_open_and_a_press_off_the_panel_closes_it() {
    let mut world = World::new();
    let panel = panel(&mut world);
    let choice = button_on(&mut world, panel, Vec2::new(20.0, 20.0));
    world.insert(choice, Text::new(""));
    world.insert(
        choice,
        UiDropdown {
            options: vec!["a".into(), "b".into()],
            ..UiDropdown::default()
        },
    );
    let mut state = UiControls::default();
    click_on(&mut world, &mut state, panel, 50.0, 40.0);
    assert_eq!(state.open_list(), Some(choice));
    let open = |world: &World| world.get::<UiDropdown>(choice).is_some_and(|d| d.open);
    assert!(open(&world), "drawn open: the panel's list, not the HUD's");
    frame(
        &mut world,
        &mut state,
        down(600.0, 500.0),
        &[(panel, Pointer::default())],
        TextInput::default(),
    );
    assert_eq!(state.open_list(), None);
    assert!(!open(&world), "closed by a press on the screen");
}

#[test]
fn a_panel_that_takes_no_part_in_a_frame_drops_its_focus() {
    let mut world = World::new();
    let panel = panel(&mut world);
    let ok = button_on(&mut world, panel, Vec2::new(20.0, 20.0));
    world.remove::<UiButton>(ok);
    world.insert(ok, UiTextField::default());
    world.insert(ok, Text::new(""));
    let mut state = UiControls::default();
    click_on(&mut world, &mut state, panel, 50.0, 40.0);
    assert_eq!(state.focused(), Some(ok));
    frame(
        &mut world,
        &mut state,
        Pointer::default(),
        &[],
        TextInput::default(),
    );
    assert_eq!(state.focused(), None, "not laid out: not focusable");
}
