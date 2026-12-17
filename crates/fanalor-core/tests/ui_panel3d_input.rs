//! A UI panel in the 3D world pressed through the pointer's ray (stage
//! 179b), headless on an 800 × 600 screen: a perspective camera at the
//! origin looking down −Z and a 1 × 0.5 m panel 2 m ahead — 400 × 200
//! points — whose controls are hovered, clicked, dragged and typed in by
//! where each pointer's ray meets its plane.

use fanalor_core::input::{ActionMap, Binding, TouchDir, TouchPhase, TouchZone};
use fanalor_core::{App, Headless, MouseButton, PointerEvent3D};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Quat, Vec2, Vec3};
use fanalor_scene::{
    hierarchy, Camera3D, Collider3D, Pickable, SceneId, Sprite2D, Text, Transform3D, UiButton,
    UiPanel3D, UiRect, UiSlider, UiTextField,
};

const FRAME: f32 = 1.0 / 60.0;
const SCREEN: Vec2 = Vec2::new(800.0, 600.0);
const MIDDLE: Vec2 = Vec2::new(400.0, 300.0);
/// The panel's points: 1 × 0.5 m at 400 a metre.
const POINTS: Vec2 = Vec2::new(400.0, 200.0);
/// The 100 × 40-point button's top-left, its middle the panel's.
const BUTTON: Vec2 = Vec2::new(150.0, 80.0);

fn spawn(world: &mut World) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    e
}

fn session_with(app: App) -> Headless {
    let mut session = Headless::new(app).with_screen(SCREEN);
    let world = session.world_mut();
    let eye = spawn(world);
    world.insert(eye, Transform3D::default());
    world.insert(eye, Camera3D::default());
    session
}

fn session() -> Headless {
    session_with(App::default())
}

/// A 1 × 0.5 m panel placed at `placement`.
fn panel(world: &mut World, placement: Transform3D) -> Entity {
    let e = spawn(world);
    world.insert(e, placement);
    world.insert(e, UiPanel3D::default());
    e
}

/// The panel 2 m ahead, turned `degrees` about y.
fn ahead(world: &mut World, degrees: f32) -> Entity {
    panel(
        world,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, -2.0))
            .with_rotation(Quat::from_rotation_y(degrees.to_radians())),
    )
}

/// A drawn rect on `parent` at `at`, `size` points.
fn rect(world: &mut World, parent: Entity, at: Vec2, size: Vec2) -> Entity {
    let e = spawn(world);
    world.insert(e, UiRect::pinned(Vec2::ZERO, at, size));
    world.insert(e, Sprite2D::new([1.0; 4]));
    hierarchy::set_parent(world, e, parent).expect("parented");
    e
}

/// The 100 × 40-point button in the middle of `panel`.
fn button(world: &mut World, panel: Entity) -> Entity {
    let e = rect(world, panel, BUTTON, Vec2::new(100.0, 40.0));
    world.insert(e, UiButton::default());
    e
}

/// Where `point`, in `panel`'s points, is seen on the screen.
fn seen(session: &Headless, panel: Entity, point: Vec2) -> Vec2 {
    let world = session.world();
    let placement = world.get::<Transform3D>(panel).expect("placed").matrix();
    let size = world.get::<UiPanel3D>(panel).expect("a panel").size;
    let local = Vec3::new(
        (point.x / POINTS.x - 0.5) * size.x,
        (0.5 - point.y / POINTS.y) * size.y,
        0.0,
    );
    Camera3D::default()
        .world_to_viewport(
            Affine3A::IDENTITY,
            SCREEN,
            placement.transform_point3(local),
        )
        .expect("in front of the camera")
}

fn hover(session: &mut Headless, at: Vec2) {
    session.input_mut().on_cursor_moved(at);
    session.step(1, FRAME);
}

/// A left click where the cursor is: how many frames clicked `control`,
/// and the world's events.
fn click(session: &mut Headless, control: Entity) -> (usize, Vec<PointerEvent3D>) {
    let mut clicks = 0;
    let mut events = Vec::new();
    for down in [true, false] {
        session.input_mut().on_mouse_button(MouseButton::Left, down);
        session.step(1, FRAME);
        clicks += usize::from(session.controls().clicked(control));
        events.extend_from_slice(session.pointer_events_3d());
    }
    (clicks, events)
}

fn click_at(session: &mut Headless, at: Vec2, control: Entity) -> usize {
    hover(session, at);
    click(session, control).0
}

#[test]
fn the_cursor_over_the_buttons_middle_hovers_it_in_a_frame_and_a_click_clicks_once() {
    let mut session = session();
    let world = session.world_mut();
    let on = ahead(world, 0.0);
    let ok = button(world, on);
    session.step(1, FRAME);
    let middle = seen(&session, on, BUTTON + Vec2::new(50.0, 20.0));
    assert!(middle.distance(MIDDLE) < 0.5, "{middle}");
    hover(&mut session, middle);
    assert!(session.controls().hovered(ok), "hovered within 1 frame");
    let (clicks, events) = click(&mut session, ok);
    assert_eq!(clicks, 1, "press and release: 1 click");
    assert!(events.is_empty(), "no world event: {events:?}");
    // A button on a panel keeps no keyboard focus: Enter across the yard
    // does not press it again.
    assert_eq!(session.controls().focused(), None);
}

#[test]
fn two_points_inside_its_edge_lands_and_two_outside_misses_square_on_and_turned() {
    for degrees in [0.0, 60.0] {
        let mut session = session();
        let world = session.world_mut();
        let on = ahead(world, degrees);
        let ok = button(world, on);
        session.step(1, FRAME);
        let middle = BUTTON + Vec2::new(50.0, 20.0);
        // Each edge: left, right, top and bottom, 2 points in and 2 out.
        let edges = [
            (Vec2::new(BUTTON.x, middle.y), Vec2::X),
            (Vec2::new(BUTTON.x + 100.0, middle.y), Vec2::NEG_X),
            (Vec2::new(middle.x, BUTTON.y), Vec2::Y),
            (Vec2::new(middle.x, BUTTON.y + 40.0), Vec2::NEG_Y),
        ];
        for (edge, inward) in edges {
            let inside = seen(&session, on, edge + inward * 2.0);
            assert_eq!(
                click_at(&mut session, inside, ok),
                1,
                "{degrees}°: {edge} in"
            );
            let outside = seen(&session, on, edge - inward * 2.0);
            hover(&mut session, outside);
            assert!(!session.controls().hovered(ok), "{degrees}°: {edge} out");
            assert_eq!(click(&mut session, ok).0, 0, "{degrees}°: {edge} out");
        }
    }
}

#[test]
fn a_crate_in_front_takes_the_pointer_and_a_wall_behind_the_panel_does_not() {
    let mut session = session();
    let world = session.world_mut();
    let on = ahead(world, 0.0);
    let ok = button(world, on);
    let crate_ = spawn(world);
    world.insert(
        crate_,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, -1.0)),
    );
    world.insert(crate_, Collider3D::cuboid(Vec3::splat(0.25)));
    session.step(1, FRAME);
    assert_eq!(click_at(&mut session, MIDDLE, ok), 0, "a crate in front: 0");
    // The crate gone, the panel hung flush on a wall's face.
    let world = session.world_mut();
    world.despawn(crate_);
    let wall = spawn(world);
    world.insert(
        wall,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, -2.5)),
    );
    world.insert(wall, Collider3D::cuboid(Vec3::new(2.0, 2.0, 0.5)));
    session.step(1, FRAME);
    assert_eq!(click_at(&mut session, MIDDLE, ok), 1, "flush on a wall: 1");
}

#[test]
fn the_hud_over_the_panel_takes_the_click() {
    let mut session = session();
    let world = session.world_mut();
    let on = ahead(world, 0.0);
    let ok = button(world, on);
    let hud = spawn(world);
    world.insert(
        hud,
        UiRect::pinned(Vec2::ZERO, MIDDLE - 50.0, Vec2::splat(100.0)),
    );
    world.insert(hud, Sprite2D::new([1.0; 4]));
    world.insert(hud, UiButton::default());
    session.step(1, FRAME);
    hover(&mut session, MIDDLE);
    let mut hud_clicks = 0;
    let mut panel_clicks = 0;
    for down in [true, false] {
        session.input_mut().on_mouse_button(MouseButton::Left, down);
        session.step(1, FRAME);
        hud_clicks += usize::from(session.controls().clicked(hud));
        panel_clicks += usize::from(session.controls().clicked(ok));
    }
    assert_eq!((hud_clicks, panel_clicks), (1, 0));
}

#[test]
fn a_slider_dragged_across_the_panel_reads_one() {
    let mut session = session();
    let world = session.world_mut();
    let on = ahead(world, 0.0);
    let bar = rect(world, on, Vec2::new(50.0, 80.0), Vec2::new(300.0, 40.0));
    world.insert(bar, UiSlider::default());
    session.step(1, FRAME);
    let first = seen(&session, on, Vec2::new(60.0, 100.0));
    hover(&mut session, first);
    session.input_mut().on_mouse_button(MouseButton::Left, true);
    session.step(1, FRAME);
    let start = session.world().get::<UiSlider>(bar).map(|s| s.value);
    assert!(
        start.is_some_and(|v| v < 0.1),
        "pressed near its start: {start:?}"
    );
    // Across and off the panel's right edge, the press held.
    for x in [150.0, 300.0, 390.0, 470.0] {
        let at = seen(&session, on, Vec2::new(x, 100.0));
        hover(&mut session, at);
    }
    session
        .input_mut()
        .on_mouse_button(MouseButton::Left, false);
    session.step(1, FRAME);
    let value = session.world().get::<UiSlider>(bar).map(|s| s.value);
    assert!(value.is_some_and(|v| (v - 1.0).abs() <= 0.01), "{value:?}");
}

#[test]
fn a_text_field_is_clicked_typed_in_and_left_by_a_click_off_it() {
    let mut session = session();
    let world = session.world_mut();
    let on = ahead(world, 0.0);
    let field = rect(world, on, Vec2::new(20.0, 20.0), Vec2::new(200.0, 40.0));
    world.insert(field, Text::new(""));
    world.insert(field, UiTextField::default());
    session.step(1, FRAME);
    let inside = seen(&session, on, Vec2::new(60.0, 40.0));
    click_at(&mut session, inside, field);
    assert_eq!(session.controls().editing(session.world()), Some(field));
    session.input_mut().typing_mut().on_commit("abc");
    session.step(1, FRAME);
    let typed = session
        .world()
        .get::<UiTextField>(field)
        .map(|f| f.text.clone());
    assert_eq!(typed.as_deref(), Some("abc"));
    // A click off it — off the panel, on nothing — ends the typing.
    click_at(&mut session, Vec2::new(20.0, 20.0), field);
    assert_eq!(session.controls().editing(session.world()), None);
}

#[test]
fn between_two_panels_one_exit_and_one_enter() {
    let mut session = session();
    let world = session.world_mut();
    let left = panel(
        world,
        Transform3D::from_translation(Vec3::new(-0.6, 0.0, -2.0)),
    );
    let right = panel(
        world,
        Transform3D::from_translation(Vec3::new(0.6, 0.0, -2.0)),
    );
    let a = button(world, left);
    let b = button(world, right);
    session.step(1, FRAME);
    let middle = BUTTON + Vec2::new(50.0, 20.0);
    let mut path = Vec::new();
    for x in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let from = seen(&session, left, middle);
        let to = seen(&session, right, middle);
        path.push(from.lerp(to, x));
    }
    let mut was = (false, false);
    let (mut exits, mut enters) = (0, 0);
    for at in path {
        hover(&mut session, at);
        let now = (session.controls().hovered(a), session.controls().hovered(b));
        exits += usize::from(was.0 && !now.0) + usize::from(was.1 && !now.1);
        enters += usize::from(!was.0 && now.0) + usize::from(!was.1 && now.1);
        was = now;
    }
    assert_eq!(was, (false, true), "on the right panel's button at the end");
    // The first enter is the left button's, from nothing.
    assert_eq!((exits, enters - 1), (1, 1));
}

/// Touches `id` down at `at` and lifts it: the frames that clicked
/// `control`.
fn tap(session: &mut Headless, id: u64, at: Vec2, control: Entity) -> usize {
    let mut clicks = 0;
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        session.input_mut().on_touch(id, phase, at);
        session.step(1, FRAME);
        clicks += usize::from(session.controls().clicked(control));
    }
    clicks
}

#[test]
fn a_tap_clicks_once_and_a_zones_finger_never() {
    let mut map = ActionMap::new();
    // The screen's bottom-left fifth steers.
    map.bind(
        "steer",
        Binding::Touch(
            TouchZone::Area {
                left: 0,
                top: 80,
                width: 20,
                height: 20,
            },
            TouchDir::Left,
        ),
    );
    let mut session = session_with(App::default().with_actions(map));
    let world = session.world_mut();
    let on = ahead(world, 0.0);
    let ok = button(world, on);
    session.step(1, FRAME);
    assert_eq!(tap(&mut session, 1, MIDDLE, ok), 1, "a tap clicks once");
    // A big panel low in the screen, its button under the zone.
    let world = session.world_mut();
    let low = panel(
        world,
        Transform3D::from_translation(Vec3::new(-1.0, -0.8, -2.0)),
    );
    let under = button(world, low);
    session.step(1, FRAME);
    let at = seen(&session, low, BUTTON + Vec2::new(50.0, 20.0));
    assert!(at.x < 160.0 && at.y > 480.0, "in the zone: {at}");
    assert_eq!(tap(&mut session, 2, at, under), 0, "a zone's finger: 0");
    assert_eq!(click_at(&mut session, at, under), 1, "the mouse there: 1");
}

#[test]
fn a_button_hides_the_pickable_behind_it_and_a_bare_part_or_a_sign_does_not() {
    let mut session = session();
    let world = session.world_mut();
    let on = ahead(world, 0.0);
    let ok = button(world, on);
    let behind = spawn(world);
    world.insert(
        behind,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, -4.0)),
    );
    world.insert(behind, Collider3D::cuboid(Vec3::new(3.0, 3.0, 0.5)));
    world.insert(behind, Pickable);
    session.step(1, FRAME);
    hover(&mut session, MIDDLE);
    let (clicks, events) = click(&mut session, ok);
    assert_eq!(clicks, 1);
    assert!(
        events.is_empty(),
        "the button's: 0 world events: {events:?}"
    );
    // The panel's bare corner, nothing drawn there: as text on the HUD,
    // clicked through to the world (Godot's defaults).
    let bare = seen(&session, on, Vec2::new(10.0, 10.0));
    hover(&mut session, bare);
    let (_, events) = click(&mut session, ok);
    assert!(
        events.iter().any(|e| e.entity == behind),
        "through the bare part: {events:?}"
    );
    // A sign: not interactive, passed through even over its button.
    session
        .world_mut()
        .get_mut::<UiPanel3D>(on)
        .expect("the panel")
        .interactive = false;
    hover(&mut session, MIDDLE);
    let (clicks, events) = click(&mut session, ok);
    assert_eq!(clicks, 0, "a sign takes no click");
    assert!(events.iter().any(|e| e.entity == behind), "{events:?}");
}

#[path = "ui_panel3d_input/press.rs"]
mod press;
#[path = "ui_panel3d_input/through.rs"]
mod through;
