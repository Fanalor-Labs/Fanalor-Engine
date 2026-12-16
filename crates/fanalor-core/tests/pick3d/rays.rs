//! What a ray meets: sensors, a filter and a reach set from a tick, the
//! camera on top, a render texture's camera — and which hook hears it.

use std::cell::Cell;
use std::rc::Rc;

use super::*;
use fanalor_assets::{AssetPath, Handle};
use fanalor_core::{Pointer3D, PointerId};
use fanalor_scene::{CameraTarget, CollisionLayers, QueryFilter, Sensor};

/// A session whose tick sets the pointers' filter and reach to these.
fn set_on_tick(filter: QueryFilter, reach: f32) -> Headless {
    session_with(App::default().with_update(move |tick| {
        tick.pointer_3d.set_filter(filter);
        tick.pointer_3d.set_reach(reach);
    }))
}

#[test]
fn a_sensor_in_front_is_looked_through_unless_the_filter_asks_for_sensors() {
    let mut session = session();
    let cube = cube(session.world_mut(), Vec3::ZERO, true);
    let trigger = self::cube(session.world_mut(), Vec3::new(0.0, 0.0, 2.0), true);
    session.world_mut().insert(trigger, Sensor);
    let entered = hover(&mut session, MIDDLE);
    assert_eq!(entered.iter().map(|e| e.entity).collect::<Vec<_>>(), [cube]);

    let mut session = set_on_tick(QueryFilter::new().with_sensors(), Pointer3D::DEFAULT_REACH);
    self::cube(session.world_mut(), Vec3::ZERO, true);
    let trigger = self::cube(session.world_mut(), Vec3::new(0.0, 0.0, 2.0), true);
    session.world_mut().insert(trigger, Sensor);
    session.step(1, FRAME);
    let entered = hover(&mut session, MIDDLE);
    assert_eq!(
        entered.iter().map(|e| e.entity).collect::<Vec<_>>(),
        [trigger]
    );
}

#[test]
fn a_reach_short_of_the_box_and_a_mask_without_its_layer_meet_nothing() {
    // The box's face is 4.5 m from the eye.
    let mut session = set_on_tick(QueryFilter::new(), 4.0);
    cube(session.world_mut(), Vec3::ZERO, true);
    session.step(1, FRAME);
    assert!(
        hover(&mut session, MIDDLE).is_empty(),
        "4 m reaches nothing"
    );
    assert_eq!(session.pointer_3d().reach(), 4.0);

    let mut session = set_on_tick(QueryFilter::new().looking_at(0b01), 1000.0);
    let glass = cube(session.world_mut(), Vec3::new(0.0, 0.0, 2.0), true);
    session.world_mut().insert(
        glass,
        CollisionLayers {
            layers: 0b10,
            mask: CollisionLayers::ALL,
        },
    );
    let cube = cube(session.world_mut(), Vec3::ZERO, true);
    session.step(1, FRAME);
    let entered = hover(&mut session, MIDDLE);
    assert_eq!(
        entered.iter().map(|e| e.entity).collect::<Vec<_>>(),
        [cube],
        "through the glass on a layer of its own"
    );
}

#[test]
fn where_two_cameras_overlap_the_one_drawn_on_top_casts() {
    let mut session = Headless::new(App::default()).with_screen(SCREEN);
    let world = session.world_mut();
    let low = camera(world, Vec3::new(0.0, 0.0, 5.0), Viewport::FULL);
    // A picture in the picture: the middle quarter of the screen.
    let middle = Viewport {
        x: 0.25,
        y: 0.25,
        width: 0.5,
        height: 0.5,
    };
    let high = camera(world, Vec3::new(10.0, 0.0, 5.0), middle);
    world.get_mut::<Camera3D>(high).expect("a camera").priority = 1;
    let here = cube(world, Vec3::ZERO, true);
    let there = cube(world, Vec3::new(10.0, 0.0, 0.0), true);
    hover(&mut session, MIDDLE);
    assert_eq!(
        session.pointer_3d().hovered_by(PointerId::Mouse),
        Some(there)
    );
    // The other one on top now.
    let world = session.world_mut();
    world.get_mut::<Camera3D>(low).expect("a camera").priority = 2;
    hover(&mut session, MIDDLE + 1.0);
    assert_eq!(
        session.pointer_3d().hovered_by(PointerId::Mouse),
        Some(here)
    );
}

#[test]
fn a_camera_drawing_into_a_render_texture_is_never_cast_through() {
    let mut session = session();
    let here = cube(session.world_mut(), Vec3::ZERO, true);
    let world = session.world_mut();
    // A monitor's camera, on top by priority, looking at another box.
    let monitor = camera(world, Vec3::new(10.0, 0.0, 5.0), Viewport::FULL);
    world
        .get_mut::<Camera3D>(monitor)
        .expect("a camera")
        .priority = 5;
    world.insert(
        monitor,
        CameraTarget {
            texture: AssetPath::new("textures/monitor.rendertexture.ron").expect("a path"),
            // Resolved, as a run with a device resolves it.
            handle: Some(Handle::forge(0, 0)),
        },
    );
    cube(world, Vec3::new(10.0, 0.0, 0.0), true);
    hover(&mut session, MIDDLE);
    assert_eq!(
        session.pointer_3d().hovered_by(PointerId::Mouse),
        Some(here)
    );
}

#[test]
fn the_fixed_hook_is_handed_no_pointer_events() {
    let per_frame = Rc::new(Cell::new(0));
    let fixed = Rc::new(Cell::new(0));
    let fixed_runs = Rc::new(Cell::new(0));
    let (frame_seen, fixed_seen, runs) = (per_frame.clone(), fixed.clone(), fixed_runs.clone());
    let app = App::default()
        .with_update(move |tick| frame_seen.set(frame_seen.get() + tick.pointer_events_3d.len()))
        .with_fixed_update(move |tick| {
            runs.set(runs.get() + 1);
            fixed_seen.set(fixed_seen.get() + tick.pointer_events_3d.len());
        });
    let mut session = session_with(app);
    cube(session.world_mut(), Vec3::ZERO, true);
    hover(&mut session, MIDDLE);
    click(&mut session);
    assert_eq!(per_frame.get(), 4, "enter, press, release, click");
    assert!(
        fixed_runs.get() >= 3,
        "the fixed hook ran: {}",
        fixed_runs.get()
    );
    assert_eq!(fixed.get(), 0);
}
