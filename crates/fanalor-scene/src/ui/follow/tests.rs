use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Vec2, Vec3};
use fanalor_render::View2D;

use super::*;
use crate::ui::{UiLayout, UiRect};
use crate::{Camera2D, Camera3D, SceneId, Transform2D, Transform3D};

const SCREEN: Vec2 = Vec2::new(640.0, 360.0);

/// A 100 × 20 tag standing on its point.
fn tag() -> UiRect {
    UiRect::pinned(Vec2::ZERO, Vec2::new(-50.0, -20.0), Vec2::new(100.0, 20.0))
}

fn spawn(world: &mut World) -> (Entity, SceneId) {
    let e = world.spawn();
    let id = SceneId::new();
    world.insert(e, id);
    (e, id)
}

fn camera_3d(world: &mut World, camera: Camera3D) -> Entity {
    let (e, _) = spawn(world);
    world.insert(e, Transform3D::default());
    world.insert(e, camera);
    e
}

fn target_3d(world: &mut World, at: Vec3) -> SceneId {
    let (e, id) = spawn(world);
    world.insert(e, Transform3D::from_translation(at));
    id
}

fn follower(world: &mut World, follow: UiFollow) -> Entity {
    let (e, _) = spawn(world);
    world.insert(e, tag());
    world.insert(e, follow);
    e
}

/// Where the tag's bottom middle — its point — landed.
fn foot(layout: &UiLayout, e: Entity) -> Option<Vec2> {
    layout
        .rect(e)
        .map(|r| Vec2::new((r.min.x + r.max.x) * 0.5, r.max.y))
}

/// `point` through the default camera at the origin, by the projection's
/// own numbers: the expected pixel, worked out apart from the code.
fn expected_3d(point: Vec3, size: Vec2) -> Vec2 {
    let fov = Projection3D::DEFAULT_FOV_Y_DEGREES.to_radians();
    let half_height = (fov * 0.5).tan() * -point.z;
    let half_width = half_height * size.x / size.y;
    Vec2::new(
        (point.x / half_width * 0.5 + 0.5) * size.x,
        (0.5 - point.y / half_height * 0.5) * size.y,
    )
}

use crate::Projection3D;

#[test]
fn a_rect_stands_over_a_projected_3d_point_within_a_pixel() {
    let mut world = World::new();
    camera_3d(&mut world, Camera3D::default());
    for point in [
        Vec3::new(0.0, 0.0, -5.0),
        Vec3::new(1.2, 0.5, -5.0),
        Vec3::new(-3.0, -1.0, -9.0),
    ] {
        let target = target_3d(&mut world, point);
        let e = follower(&mut world, UiFollow::new(target));
        let layout = UiLayout::from_world(&world, SCREEN);
        let at = foot(&layout, e).expect("shown");
        let want = expected_3d(point, SCREEN);
        assert!(
            (at - want).abs().max_element() <= 1.0,
            "{point}: {at} vs {want}"
        );
        // And the public projection says the same.
        let public = Camera3D::default()
            .world_to_viewport(Affine3A::IDENTITY, SCREEN, point)
            .expect("in front");
        assert!((public - want).abs().max_element() <= 1.0);
    }
}

#[test]
fn a_rect_is_hidden_behind_the_camera_with_what_is_under_it() {
    let mut world = World::new();
    camera_3d(&mut world, Camera3D::default());
    let target = target_3d(&mut world, Vec3::new(0.0, 0.0, 4.0));
    let e = follower(&mut world, UiFollow::new(target));
    let (child, _) = spawn(&mut world);
    world.insert(child, UiRect::stretched(2.0));
    crate::hierarchy::set_parent(&mut world, child, e).expect("parents");
    let layout = UiLayout::from_world(&world, SCREEN);
    assert_eq!(layout.rect(e), None);
    assert_eq!(layout.rect(child), None);
    // A missing target hides it too.
    let gone = follower(&mut world, UiFollow::new(SceneId::new()));
    assert_eq!(UiLayout::from_world(&world, SCREEN).rect(gone), None);
}

#[test]
fn off_screen_is_drawn_there_unless_asked_to_hide() {
    let mut world = World::new();
    camera_3d(&mut world, Camera3D::default());
    let target = target_3d(&mut world, Vec3::new(-40.0, 0.0, -5.0));
    let shown = follower(&mut world, UiFollow::new(target));
    let hidden = follower(
        &mut world,
        UiFollow {
            hide_offscreen: true,
            ..UiFollow::new(target)
        },
    );
    let layout = UiLayout::from_world(&world, SCREEN);
    assert!(foot(&layout, shown).expect("shown").x < 0.0);
    assert_eq!(layout.rect(hidden), None);
}

#[test]
fn the_offset_moves_it_and_a_split_viewport_frames_it() {
    let mut world = World::new();
    // The right half of the screen.
    camera_3d(
        &mut world,
        Camera3D {
            viewport: crate::Viewport {
                x: 0.5,
                y: 0.0,
                width: 0.5,
                height: 1.0,
            },
            ..Camera3D::default()
        },
    );
    let target = target_3d(&mut world, Vec3::new(0.0, 0.0, -5.0));
    let e = follower(
        &mut world,
        UiFollow {
            offset: Vec2::new(0.0, -30.0),
            ..UiFollow::new(target)
        },
    );
    let layout = UiLayout::from_world(&world, SCREEN);
    let at = foot(&layout, e).expect("shown");
    let want = Vec2::new(480.0, 150.0);
    assert!((at - want).abs().max_element() <= 1.0, "{at}");
}

#[test]
fn at_a_priority_tie_the_camera_the_frame_draws_on_top_is_followed() {
    let mut world = World::new();
    // Two full-screen cameras at one priority: the frame draws the later
    // entity over, and prunes, the earlier.
    let under = camera_3d(&mut world, Camera3D::default());
    let over = camera_3d(&mut world, Camera3D::default());
    world.insert(
        over,
        Transform3D::from_translation(Vec3::new(2.0, 0.0, 0.0)),
    );
    let screen = crate::camera::screen_shots(&world);
    assert_eq!(screen.last().map(|s| s.entity()), Some(over));
    assert!(!screen.iter().any(|s| s.entity() == under));
    let point = Vec3::new(0.0, 0.0, -5.0);
    let target = target_3d(&mut world, point);
    let e = follower(&mut world, UiFollow::new(target));
    let at = foot(&UiLayout::from_world(&world, SCREEN), e).expect("shown");
    // Through `over`, 2 m to the right: the point is left of the middle.
    let want = expected_3d(point - Vec3::new(2.0, 0.0, 0.0), SCREEN);
    assert!((at - want).abs().max_element() <= 1.0, "{at} vs {want}");
}

#[test]
fn a_picture_in_picture_inset_over_the_screen_is_not_followed() {
    let mut world = World::new();
    camera_3d(&mut world, Camera3D::default());
    // An inset of higher priority in the top right, seeing the target too.
    camera_3d(
        &mut world,
        Camera3D {
            viewport: crate::Viewport {
                x: 0.7,
                y: 0.0,
                width: 0.3,
                height: 0.3,
            },
            ..Camera3D::default().with_priority(1)
        },
    );
    let point = Vec3::new(0.5, 0.2, -5.0);
    let target = target_3d(&mut world, point);
    let e = follower(&mut world, UiFollow::new(target));
    let at = foot(&UiLayout::from_world(&world, SCREEN), e).expect("shown");
    let want = expected_3d(point, SCREEN);
    assert!((at - want).abs().max_element() <= 1.0, "{at} vs {want}");
}

#[test]
fn a_2d_target_is_followed_through_the_2d_camera() {
    let mut world = World::new();
    let (camera, _) = spawn(&mut world);
    world.insert(camera, Transform2D::from_translation(Vec2::new(1.0, 1.0)));
    world.insert(camera, Camera2D::new(5.0));
    let (t, target) = spawn(&mut world);
    world.insert(t, Transform2D::from_translation(Vec2::new(3.0, 2.0)));
    let e = follower(&mut world, UiFollow::new(target));
    let layout = UiLayout::from_world(&world, SCREEN);
    let at = foot(&layout, e).expect("shown");
    let half = View2D::new(Vec2::ONE, 1.0 / 5.0, SCREEN.x / SCREEN.y).half_extents();
    let offset = Vec2::new(2.0, 1.0) / half;
    let want = Vec2::new(
        (offset.x * 0.5 + 0.5) * SCREEN.x,
        (0.5 - offset.y * 0.5) * SCREEN.y,
    );
    assert!((at - want).abs().max_element() <= 1.0, "{at} vs {want}");
}

#[test]
fn a_follow_is_written_short() {
    let id = SceneId::new();
    let follow = UiFollow::new(id);
    let text = ron::to_string(&follow).expect("serialises");
    assert!(!text.contains("offset") && !text.contains("hide"), "{text}");
    assert_eq!(ron::from_str::<UiFollow>(&text).expect("parses"), follow);
    let mut moved = follow;
    let other = SceneId::new();
    moved.remap(&|_| Some(other));
    assert_eq!(moved.target, Some(other));
}
