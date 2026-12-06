//! The frame's order over render textures: a shot filling a texture
//! before the shots showing it, and the cycles that order cannot keep.

use fanalor_assets::{AssetPath, Handle};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;

use super::frame_tests::{camera_2d, camera_3d, order, SCREEN};
use super::*;
use crate::{Camera3D, SceneId, Sprite2D, Transform2D, UiRect};

/// Points `camera` at a render texture resolved to `handle`.
fn into_texture(world: &mut World, camera: Entity, handle: Handle<fanalor_render::Texture>) {
    let mut target = CameraTarget::new(AssetPath::new("t.rendertexture.ron").expect("a path"));
    target.handle = Some(handle);
    world.insert(camera, target);
}

/// A world sprite showing the texture `handle`.
fn showing(world: &mut World, handle: Handle<fanalor_render::Texture>) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform2D::from_translation(Vec2::ZERO));
    world.insert(
        e,
        Sprite2D {
            texture_handle: Some(handle),
            ..Sprite2D::default()
        },
    );
    e
}

#[test]
fn a_texture_shot_draws_after_the_shot_filling_a_texture_it_shows() {
    let mut world = World::new();
    let minimap = Handle::forge(7, 0);
    let monitor = Handle::forge(8, 0);
    // A 2D camera into `monitor`, low priority, whose world shows the 3D
    // minimap; the 3D camera into `minimap` has the higher priority.
    let flat = camera_2d(&mut world, Camera2D::default());
    into_texture(&mut world, flat, monitor);
    let deep = camera_3d(&mut world, Camera3D::default().with_priority(5));
    into_texture(&mut world, deep, minimap);
    showing(&mut world, minimap);
    let frame = frame_shots(&world, SCREEN);
    assert_eq!(order(&frame), vec![(deep, false), (flat, false)]);
    assert!(frame.cycle.is_empty());
    assert_eq!(frame.screen().count(), 0);
    // A HUD image is drawn after every shot: it orders nothing.
    let mut world = World::new();
    let flat = camera_2d(&mut world, Camera2D::default());
    into_texture(&mut world, flat, monitor);
    let other = camera_2d(&mut world, Camera2D::default().with_priority(1));
    into_texture(&mut world, other, minimap);
    let hud = showing(&mut world, monitor);
    world.insert(hud, UiRect::default());
    assert_eq!(
        order(&frame_shots(&world, SCREEN)),
        vec![(flat, false), (other, false)]
    );
}

#[test]
fn a_3d_texture_shot_draws_after_the_2d_one_its_surfaces_show() {
    let mut world = World::new();
    let (screen_tex, monitor) = (Handle::forge(1, 0), Handle::forge(2, 0));
    // At a tie 3D draws first — unless its surfaces show the 2D texture.
    let deep = camera_3d(&mut world, Camera3D::default());
    into_texture(&mut world, deep, monitor);
    let flat = camera_2d(&mut world, Camera2D::default());
    into_texture(&mut world, flat, screen_tex);
    assert_eq!(
        order(&frame_shots(&world, SCREEN)),
        vec![(deep, false), (flat, false)]
    );
    let shown = std::collections::HashSet::from([screen_tex, monitor]);
    let frame = frame_shots_showing(&world, SCREEN, &shown);
    // Its own texture among those shown orders nothing: no cycle.
    assert_eq!(order(&frame), vec![(flat, false), (deep, false)]);
    assert!(frame.cycle.is_empty());
}

#[test]
fn two_texture_shots_showing_each_other_are_a_cycle() {
    let mut world = World::new();
    let (a_tex, b_tex) = (Handle::forge(1, 0), Handle::forge(2, 0));
    let a = camera_2d(&mut world, Camera2D::default());
    into_texture(&mut world, a, a_tex);
    let b = camera_2d(&mut world, Camera2D::default().with_priority(1));
    into_texture(&mut world, b, b_tex);
    showing(&mut world, a_tex);
    showing(&mut world, b_tex);
    let frame = frame_shots(&world, SCREEN);
    // Each 2D camera shows the other's texture, not its own: the first by
    // priority draws first, with the other's last frame.
    assert_eq!(order(&frame), vec![(a, false), (b, false)]);
    assert_eq!(frame.cycle, vec![a]);
}

#[test]
fn a_cycle_is_broken_at_a_producer_inside_it() {
    let mut world = World::new();
    let (a_tex, b_tex, c_tex) = (
        Handle::forge(1, 0),
        Handle::forge(2, 0),
        Handle::forge(3, 0),
    );
    let a = camera_2d(&mut world, Camera2D::default());
    into_texture(&mut world, a, a_tex);
    let b = camera_2d(&mut world, Camera2D::default().with_priority(1));
    into_texture(&mut world, b, b_tex);
    let c = camera_2d(&mut world, Camera2D::default().with_priority(2));
    into_texture(&mut world, c, c_tex);
    // The world shows B's and C's textures: B and C may show each other,
    // A shows both and fills nothing anyone shows.
    showing(&mut world, b_tex);
    showing(&mut world, c_tex);
    let frame = frame_shots(&world, SCREEN);
    assert_eq!(order(&frame), vec![(b, false), (c, false), (a, false)]);
    assert_eq!(frame.cycle, vec![b], "B goes first, with C's last frame");
}
