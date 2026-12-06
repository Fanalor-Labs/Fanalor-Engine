//! The frame's order over both dimensions: priority, 3D first at a tie,
//! pruning within a dimension, overlays. Producers before consumers are
//! in `frame_texture_tests.rs`.

use fanalor_assets::AssetPath;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;

use super::*;
use crate::{Camera3D, CameraClear, SceneId, Transform2D, Transform3D};

/// The screen the frames are laid on.
pub(super) const SCREEN: (u32, u32) = (1280, 720);

pub(super) fn camera_2d(world: &mut World, camera: Camera2D) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform2D::default());
    world.insert(e, camera);
    e
}

pub(super) fn camera_3d(world: &mut World, camera: Camera3D) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform3D::from_translation(Vec3::Z * 5.0));
    world.insert(e, camera);
    e
}

pub(super) fn order(frame: &FrameShots) -> Vec<(Entity, bool)> {
    frame
        .shots
        .iter()
        .map(|s| (s.shot.entity(), s.overlay))
        .collect()
}

#[test]
fn at_equal_priority_3d_draws_first_and_2d_over_it_is_an_overlay() {
    let mut world = World::new();
    // Spawned 2D first, so only the tie-break puts 3D first.
    let flat = camera_2d(&mut world, Camera2D::default());
    let deep = camera_3d(&mut world, Camera3D::default());
    let frame = frame_shots(&world, SCREEN);
    assert_eq!(order(&frame), vec![(deep, false), (flat, true)]);
    assert!(frame.has_3d());
    assert!(frame.cycle.is_empty());
}

#[test]
fn priority_is_the_order_so_a_3d_picture_in_a_picture_draws_over_2d() {
    let mut world = World::new();
    let game = camera_2d(&mut world, Camera2D::default());
    let preview = camera_3d(
        &mut world,
        Camera3D {
            viewport: Viewport {
                x: 0.6,
                y: 0.1,
                width: 0.3,
                height: 0.3,
            },
            ..Camera3D::default().with_priority(1)
        },
    );
    let frame = frame_shots(&world, SCREEN);
    // The 2D game first; the 3D preview over it, see-through around its model.
    assert_eq!(order(&frame), vec![(game, false), (preview, true)]);
    // A colour of its own makes it opaque.
    world.get_mut::<Camera3D>(preview).expect("spawned").clear =
        CameraClear::Color([0.0, 0.0, 0.0, 1.0]);
    assert_eq!(
        order(&frame_shots(&world, SCREEN)),
        vec![(game, false), (preview, false)]
    );
}

#[test]
fn pruning_holds_within_a_dimension_only() {
    let mut world = World::new();
    // Two full-screen 2D cameras with nothing between: only the higher
    // draws, as in 0.4.
    let low = camera_2d(&mut world, Camera2D::default());
    let high = camera_2d(&mut world, Camera2D::default().with_priority(1));
    // A 3D camera under both is never hidden by either.
    let deep = camera_3d(&mut world, Camera3D::default());
    let frame = frame_shots(&world, SCREEN);
    assert_eq!(order(&frame), vec![(deep, false), (high, true)]);
    assert!(!order(&frame).iter().any(|(e, _)| *e == low));
    // Two more full-screen 3D cameras over them: the higher hides the one
    // just under it, not the first, which the 2D layer separates from it.
    camera_3d(&mut world, Camera3D::default().with_priority(2));
    let higher = camera_3d(&mut world, Camera3D::default().with_priority(3));
    let frame = frame_shots(&world, SCREEN);
    assert_eq!(
        order(&frame),
        vec![(deep, false), (high, true), (higher, true)]
    );
}

#[test]
fn a_split_screen_of_3d_left_and_2d_right_has_no_overlay() {
    let mut world = World::new();
    let left = camera_3d(
        &mut world,
        Camera3D {
            viewport: Viewport::LEFT,
            ..Camera3D::default()
        },
    );
    let right = camera_2d(
        &mut world,
        Camera2D {
            viewport: Viewport::RIGHT,
            ..Camera2D::default()
        },
    );
    assert_eq!(
        order(&frame_shots(&world, SCREEN)),
        vec![(left, false), (right, false)]
    );
}

#[test]
fn an_unresolved_or_inactive_3d_camera_is_left_out() {
    let mut world = World::new();
    let unresolved = camera_3d(&mut world, Camera3D::default());
    world.insert(
        unresolved,
        CameraTarget::new(AssetPath::new("m.rendertexture.ron").expect("a path")),
    );
    camera_3d(
        &mut world,
        Camera3D {
            active: false,
            ..Camera3D::default()
        },
    );
    let frame = frame_shots(&world, SCREEN);
    assert!(frame.shots.is_empty());
    assert!(!frame.has_3d());
}

#[test]
fn a_camera_of_the_other_dimension_between_two_keeps_the_earlier() {
    let mut world = World::new();
    let back = camera_3d(&mut world, Camera3D::default());
    let flat = camera_2d(&mut world, Camera2D::default().with_priority(1));
    let front = camera_3d(&mut world, Camera3D::default().with_priority(2));
    // The 2D layer sits between the two 3D worlds: none is a framing the
    // later one replaces.
    assert_eq!(
        order(&frame_shots(&world, SCREEN)),
        vec![(back, false), (flat, true), (front, true)]
    );
    // With nothing between them the later full-screen camera hides the
    // earlier, as stage 84 prunes.
    world.get_mut::<Camera2D>(flat).expect("spawned").priority = 3;
    assert_eq!(
        order(&frame_shots(&world, SCREEN)),
        vec![(front, false), (flat, true)]
    );
}

#[test]
fn adjoining_viewports_never_overlap() {
    // Every pair of rectangles meeting on a 0.01 grid, side by side and
    // one over the other: a 3D camera then a 2D one, never an overlay.
    for step in 1..100 {
        let cut = step as f32 * 0.01;
        for (first, second) in [
            (
                Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: cut,
                    height: 1.0,
                },
                Viewport {
                    x: cut,
                    y: 0.0,
                    width: 1.0 - cut,
                    height: 1.0,
                },
            ),
            (
                Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: cut,
                },
                Viewport {
                    x: 0.0,
                    y: cut,
                    width: 1.0,
                    height: 1.0 - cut,
                },
            ),
        ] {
            let mut world = World::new();
            camera_3d(
                &mut world,
                Camera3D {
                    viewport: first,
                    ..Camera3D::default()
                },
            );
            camera_2d(
                &mut world,
                Camera2D {
                    viewport: second,
                    ..Camera2D::default()
                },
            );
            let frame = frame_shots(&world, SCREEN);
            assert!(
                frame.shots.iter().all(|s| !s.overlay),
                "{cut}: {first:?} {second:?}"
            );
        }
    }
}
