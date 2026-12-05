use std::f32::consts::PI;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec2, Vec3};

use super::*;
use crate::hierarchy::{drawn_matrix_2d, drawn_matrix_3d, set_parent};
use crate::{
    CharacterBody2D, CharacterBody3D, RigidBody2D, RigidBody3D, SceneId, Transform2D, Transform3D,
    WorldTransforms2D, WorldTransforms3D,
};

fn body_2d(world: &mut World, transform: Transform2D) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, transform);
    world.insert(entity, RigidBody2D::new_dynamic(1.0));
    entity
}

fn at(x: f32) -> Transform2D {
    Transform2D::from_translation(Vec2::new(x, 0.0))
}

/// One tick that moves `entity` from where it is to `to`.
fn tick_to(world: &mut World, entity: Entity, to: Transform2D) {
    begin_tick(world);
    *world.get_mut::<Transform2D>(entity).expect("a transform") = to;
    end_tick(world);
}

fn drawn_x(world: &World, entity: Entity) -> f32 {
    WorldTransforms2D::drawn(world)
        .matrix(entity)
        .transform_point2(Vec2::ZERO)
        .x
}

#[test]
fn a_spawn_starts_unblended() {
    let mut world = World::new();
    let ball = body_2d(&mut world, at(3.0));
    blend(&mut world, 0.5);
    assert_eq!(drawn_x(&world, ball), 3.0, "nothing remembered yet");
    // Spawned inside the fixed tick: its first end is both ends.
    end_tick(&mut world);
    blend(&mut world, 0.5);
    assert_eq!(drawn_x(&world, ball), 3.0);
}

#[test]
fn a_frame_draws_between_the_ticks_ends_and_the_component_keeps_the_tick() {
    let mut world = World::new();
    let ball = body_2d(&mut world, at(0.0));
    tick_to(&mut world, ball, at(1.0));
    blend(&mut world, 0.25);
    assert!((drawn_x(&world, ball) - 0.25).abs() < 1e-6);
    assert_eq!(
        world.get::<Transform2D>(ball).map(|t| t.translation.x),
        Some(1.0)
    );
    assert!((drawn_matrix_2d(&world, ball).transform_point2(Vec2::ZERO).x - 0.25).abs() < 1e-6);
    // Two ticks in one frame blend between the last two.
    tick_to(&mut world, ball, at(2.0));
    tick_to(&mut world, ball, at(3.0));
    blend(&mut world, 0.5);
    assert!((drawn_x(&world, ball) - 2.5).abs() < 1e-6);
    // The fraction is clamped, and not a number draws the end.
    blend(&mut world, 7.0);
    assert_eq!(drawn_x(&world, ball), 3.0);
    blend(&mut world, f32::NAN);
    assert_eq!(drawn_x(&world, ball), 3.0);
}

#[test]
fn a_write_since_the_last_step_is_drawn_where_it_wrote() {
    let mut world = World::new();
    let ball = body_2d(&mut world, at(0.0));
    tick_to(&mut world, ball, at(1.0));
    blend(&mut world, 0.5);
    world.get_mut::<Transform2D>(ball).expect("t").translation.x = 9.0;
    assert_eq!(drawn_x(&world, ball), 9.0, "never pulled back");
    // And the next tick starts from there, not from the step's end.
    tick_to(&mut world, ball, at(10.0));
    blend(&mut world, 0.5);
    assert!((drawn_x(&world, ball) - 9.5).abs() < 1e-6);
}

#[test]
fn a_2d_turn_blends_the_short_way_and_3d_by_slerp() {
    let mut world = World::new();
    let wheel = body_2d(&mut world, Transform2D::default().with_rotation(3.0));
    tick_to(
        &mut world,
        wheel,
        Transform2D::default().with_rotation(-3.0),
    );
    blend(&mut world, 0.5);
    let turned = crate::hierarchy::drawn_local::<Transform2D>(&world, wheel)
        .expect("a transform")
        .rotation;
    assert!((turned.abs() - PI).abs() < 1e-4, "through π: {turned}");

    let spinner = world.spawn();
    world.insert(spinner, Transform3D::default());
    world.insert(spinner, RigidBody3D::new_dynamic(1.0));
    begin_tick(&mut world);
    *world.get_mut::<Transform3D>(spinner).expect("t") = Transform3D::from_translation(Vec3::X)
        .with_rotation(Quat::from_rotation_y(170f32.to_radians()));
    end_tick(&mut world);
    blend(&mut world, 0.5);
    let drawn = WorldTransforms3D::drawn(&world).matrix(spinner);
    assert!(drawn
        .translation
        .abs_diff_eq(Vec3::new(0.5, 0.0, 0.0).into(), 1e-6));
    let (_, rotation, _) = drawn.to_scale_rotation_translation();
    let expected = Quat::from_rotation_y(85f32.to_radians());
    assert!(rotation.angle_between(expected) < 1e-4, "{rotation:?}");
    assert!(drawn.abs_diff_eq(drawn_matrix_3d(&world, spinner), 1e-6));
}

#[test]
fn a_child_composes_from_its_drawn_parent() {
    let mut world = World::new();
    let ball = body_2d(&mut world, at(0.0));
    let child = world.spawn();
    world.insert(child, SceneId::new());
    world.insert(child, Transform2D::from_translation(Vec2::new(0.0, 2.0)));
    set_parent(&mut world, child, ball).expect("a plain reparent");
    tick_to(&mut world, ball, at(4.0));
    blend(&mut world, 0.5);
    let drawn = WorldTransforms2D::drawn(&world).matrix(child);
    assert!((drawn.transform_point2(Vec2::ZERO) - Vec2::new(2.0, 2.0)).length() < 1e-6);
    assert!(drawn.abs_diff_eq(drawn_matrix_2d(&world, child), 1e-6));

    // 3D too: a camera under a body follows the blend.
    let body = world.spawn();
    world.insert(body, SceneId::new());
    world.insert(body, Transform3D::default());
    world.insert(body, RigidBody3D::new_dynamic(1.0));
    let eye = world.spawn();
    world.insert(eye, SceneId::new());
    world.insert(eye, Transform3D::from_translation(Vec3::Y));
    set_parent(&mut world, eye, body).expect("a plain reparent");
    begin_tick(&mut world);
    world.get_mut::<Transform3D>(body).expect("t").translation = Vec3::new(0.0, 0.0, -2.0);
    end_tick(&mut world);
    blend(&mut world, 0.25);
    let placed = drawn_matrix_3d(&world, eye).translation;
    assert!(placed.abs_diff_eq(Vec3::new(0.0, 1.0, -0.5).into(), 1e-6));
}

#[test]
fn a_reset_starts_the_blend_where_the_teleport_landed() {
    let mut world = World::new();
    let ball = body_2d(&mut world, at(0.0));
    let child = world.spawn();
    world.insert(child, Transform2D::default());
    world.insert(child, InterpolatedPose);
    world.insert(child, SceneId::new());
    set_parent(&mut world, child, ball).expect("a plain reparent");
    tick_to(&mut world, ball, at(1.0));

    // In the fixed tick: teleported, reset, then the step moves it on.
    begin_tick(&mut world);
    world.get_mut::<Transform2D>(ball).expect("t").translation.x = 100.0;
    world
        .get_mut::<Transform2D>(child)
        .expect("t")
        .translation
        .x = 5.0;
    reset_interpolation(&mut world, ball);
    world.get_mut::<Transform2D>(ball).expect("t").translation.x = 101.0;
    end_tick(&mut world);
    for fraction in [0.0, 0.5, 1.0] {
        blend(&mut world, fraction);
        let x = drawn_x(&world, ball);
        assert!((100.0..=101.0).contains(&x), "{fraction}: {x}");
        let local =
            crate::hierarchy::drawn_local::<Transform2D>(&world, child).expect("a transform");
        assert_eq!(local.translation.x, 5.0, "the child was reset too");
    }
}

#[test]
fn only_bodies_characters_and_marked_entities_are_remembered() {
    let mut world = World::new();
    let ball = body_2d(&mut world, at(0.0));
    let walker = world.spawn();
    world.insert(walker, Transform2D::default());
    world.insert(walker, CharacterBody2D::default());
    let marked = world.spawn();
    world.insert(marked, Transform3D::default());
    world.insert(marked, InterpolatedPose);
    let runner = world.spawn();
    world.insert(runner, Transform3D::default());
    world.insert(runner, CharacterBody3D::default());
    let plain = world.spawn();
    world.insert(plain, Transform2D::default());
    // A mark with the other dimension's body: remembered in its own.
    let flat_mark = world.spawn();
    world.insert(flat_mark, Transform2D::default());
    world.insert(flat_mark, RigidBody3D::new_dynamic(1.0));

    begin_tick(&mut world);
    end_tick(&mut world);
    let has_2d = |world: &World, e| world.get::<TickPoses<Transform2D>>(e).is_some();
    let has_3d = |world: &World, e| world.get::<TickPoses<Transform3D>>(e).is_some();
    assert!(has_2d(&world, ball) && has_2d(&world, walker) && has_3d(&world, marked));
    assert!(has_3d(&world, runner) && !has_2d(&world, runner));
    assert!(!has_2d(&world, plain) && !has_2d(&world, flat_mark) && !has_3d(&world, flat_mark));

    // A body taken away is forgotten at the next tick's end; clear forgets all.
    world.remove::<RigidBody2D>(ball);
    begin_tick(&mut world);
    end_tick(&mut world);
    assert!(!has_2d(&world, ball));
    clear(&mut world);
    assert!(!has_2d(&world, walker) && !has_3d(&world, marked));
}

#[test]
fn with_nothing_interpolated_the_drawn_pass_is_the_stored_one_bit_for_bit() {
    let mut world = World::new();
    let ball = body_2d(
        &mut world,
        Transform2D::from_translation(Vec2::new(1.25, -3.5))
            .with_rotation(0.7)
            .with_scale(Vec2::new(2.0, 0.5)),
    );
    let child = world.spawn();
    world.insert(child, Transform2D::from_translation(Vec2::new(0.3, 0.1)));
    world.insert(child, SceneId::new());
    set_parent(&mut world, child, ball).expect("a plain reparent");
    let (drawn, stored) = (
        WorldTransforms2D::drawn(&world),
        WorldTransforms2D::from_world(&world),
    );
    for entity in [ball, child] {
        assert_eq!(drawn.get(entity), stored.get(entity));
        assert_eq!(
            drawn_matrix_2d(&world, entity),
            crate::hierarchy::world_matrix_2d(&world, entity)
        );
    }
    // Remembered and still: the blend of two equal poses is that pose.
    let still = *world.get::<Transform2D>(ball).expect("t");
    tick_to(&mut world, ball, still);
    blend(&mut world, 0.37);
    assert_eq!(
        WorldTransforms2D::drawn(&world).get(child),
        WorldTransforms2D::from_world(&world).get(child)
    );
}

#[test]
fn a_camera_and_a_collider_shadow_are_placed_where_their_body_is_drawn() {
    let mut world = World::new();
    let ball = body_2d(&mut world, at(0.0));
    world.insert(ball, crate::Camera2D::default());
    world.insert(ball, crate::Collider2D::Circle { radius: 0.5 });
    world.insert(ball, crate::ShadowCaster2D::default());
    tick_to(&mut world, ball, at(2.0).with_rotation(0.4));
    blend(&mut world, 0.5);
    let (position, turn) = crate::camera::placement(&world, ball);
    assert!((position - Vec2::new(1.0, 0.0)).length() < 1e-6);
    assert!((turn - 0.2).abs() < 1e-6, "its own turn, drawn: {turn}");
    let shadows = crate::shadow_caster::occluders(&world, &WorldTransforms2D::drawn(&world), None);
    let centre = shadows[0].points.iter().sum::<Vec2>() / shadows[0].points.len() as f32;
    assert!((centre - Vec2::new(1.0, 0.0)).length() < 1e-4, "{centre}");
}

#[test]
fn a_collider_shadow_follows_the_pose_its_caller_asks_for() {
    // The frame's lights cast from the drawn pose; the editor's outline of
    // the selected caster, and occluders over stored transforms, from the
    // true one — as polygon casters and the physics overlay are.
    let mut world = World::new();
    let ball = body_2d(&mut world, at(0.0));
    world.insert(ball, crate::Collider2D::Circle { radius: 0.5 });
    world.insert(ball, crate::ShadowCaster2D::default());
    tick_to(&mut world, ball, at(2.0));
    blend(&mut world, 0.5);
    let centre = |shadows: Vec<fanalor_render::Occluder>| {
        let points = &shadows[0].points;
        points.iter().sum::<Vec2>() / points.len() as f32
    };
    let use_drawn = WorldTransforms2D::drawn(&world);
    let stored = WorldTransforms2D::from_world(&world);
    let drawn_at = centre(crate::shadow_caster::occluders(&world, &use_drawn, None));
    let true_at = centre(crate::shadow_caster::occluders(&world, &stored, None));
    let selected = centre(crate::shadow_caster::outlines_of(&world, ball, None));
    assert!((drawn_at.x - 1.0).abs() < 1e-4, "{drawn_at}");
    assert!((true_at.x - 2.0).abs() < 1e-4, "stored: {true_at}");
    assert!((selected.x - 2.0).abs() < 1e-4, "the editor's: {selected}");
}
