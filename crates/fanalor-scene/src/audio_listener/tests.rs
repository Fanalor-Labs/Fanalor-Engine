use super::*;
use crate::transform::Transform2D;

fn spawn(world: &mut World, listener: AudioListener) -> Entity {
    let entity = world.spawn();
    world.insert(entity, Transform2D::from_translation(Vec2::ZERO));
    world.insert(entity, listener);
    entity
}

#[test]
fn a_scene_without_a_listener_has_no_active_one() {
    let mut world = World::new();
    world.spawn();
    assert_eq!(active(&world), None);
}

#[test]
fn the_only_listener_is_the_active_one() {
    let mut world = World::new();
    let ears = spawn(&mut world, AudioListener::default());
    assert_eq!(active(&world), Some(ears));
}

#[test]
fn an_inactive_listener_is_never_chosen() {
    let mut world = World::new();
    spawn(&mut world, AudioListener { active: false });
    let ears = spawn(&mut world, AudioListener::default());

    assert_eq!(active(&world), Some(ears));
}

#[test]
fn two_listeners_resolve_to_the_lower_entity_index() {
    // A mistake, made deterministic: the same scene must be heard the same
    // way twice, whatever order the query happens to walk.
    let mut world = World::new();
    let first = spawn(&mut world, AudioListener::default());
    let second = spawn(&mut world, AudioListener::default());

    assert!(first.index() < second.index());
    assert_eq!(active(&world), Some(first));
}

#[test]
fn a_scene_without_a_listener_is_heard_from_nowhere() {
    let world = World::new();
    assert_eq!(position(&world), None);
}

#[test]
fn the_listener_is_heard_from_where_its_transform_says() {
    let mut world = World::new();
    let ears = spawn(&mut world, AudioListener::default());
    world.insert(ears, Transform2D::from_translation(Vec2::new(3.0, -4.0)));

    assert_eq!(position(&world), Some(Vec2::new(3.0, -4.0)));
}

#[test]
fn a_parented_listener_is_where_its_parent_put_it() {
    // The whole reason it is a component: hung off the character, it
    // follows without a follow system.
    let mut world = World::new();
    let rig = world.spawn();
    world.insert(rig, crate::scene_id::SceneId::new());
    world.insert(rig, Transform2D::from_translation(Vec2::new(10.0, 0.0)));

    let ears = spawn(&mut world, AudioListener::default());
    world.insert(ears, crate::scene_id::SceneId::new());
    world.insert(ears, Transform2D::from_translation(Vec2::new(1.0, 2.0)));
    crate::hierarchy::set_parent(&mut world, ears, rig).expect("a plain reparent");

    let heard = position(&world).expect("it is active");
    assert!((heard - Vec2::new(11.0, 2.0)).length() < 1e-5);
}

#[test]
fn a_listener_needs_no_transform_to_be_chosen() {
    // It is then at the origin, which is what the identity matrix already
    // means everywhere else in the scene.
    let mut world = World::new();
    let entity = world.spawn();
    world.insert(entity, AudioListener::default());

    assert_eq!(active(&world), Some(entity));
}

mod three {
    use fanalor_render::glam::{Quat, Vec3};

    use super::*;
    use crate::transform3d::Transform3D;

    fn spawn_3d(world: &mut World, transform: Transform3D) -> Entity {
        let entity = world.spawn();
        world.insert(entity, transform);
        world.insert(entity, AudioListener::default());
        entity
    }

    #[test]
    fn a_3d_listener_hears_3d_and_the_2d_one_2d() {
        let mut world = World::new();
        // The 3D one first: lower index, so `active` names it, yet the 2D
        // sources are still heard through the 2D one.
        let deep = spawn_3d(&mut world, Transform3D::default());
        let flat = spawn(&mut world, AudioListener::default());
        assert!(deep.index() < flat.index());
        assert_eq!(active(&world), Some(deep));
        assert_eq!(active_in(&world, Dimension::D3), Some(deep));
        assert_eq!(active_in(&world, Dimension::D2), Some(flat));
        assert_eq!(heard_in(&world, deep), Dimension::D3);
    }

    #[test]
    fn a_lone_3d_listener_gives_2d_sources_no_ears() {
        let mut world = World::new();
        spawn_3d(
            &mut world,
            Transform3D::from_translation(Vec3::new(1.0, 2.0, 3.0)),
        );
        assert_eq!(position(&world), None, "a 2D source ignores it");
        let ears = ears_3d(&world).expect("the 3D one");
        assert_eq!(ears.position, Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn a_listener_with_no_transform_stays_the_2d_one() {
        let mut world = World::new();
        let entity = world.spawn();
        world.insert(entity, AudioListener::default());
        assert_eq!(heard_in(&world, entity), Dimension::D2);
        assert_eq!(position(&world), Some(Vec2::ZERO));
        assert_eq!(ears_3d(&world), None);
    }

    #[test]
    fn a_grouping_node_under_a_3d_camera_is_a_3d_listener() {
        let mut world = World::new();
        let camera = world.spawn();
        world.insert(camera, crate::scene_id::SceneId::new());
        world.insert(
            camera,
            Transform3D::from_translation(Vec3::new(0.0, 5.0, 0.0)),
        );
        let ears = world.spawn();
        world.insert(ears, crate::scene_id::SceneId::new());
        world.insert(ears, AudioListener::default());
        crate::hierarchy::set_parent(&mut world, ears, camera).expect("a plain reparent");
        assert_eq!(heard_in(&world, ears), Dimension::D3);
        let frame = ears_3d(&world).expect("heard in 3D");
        assert!((frame.position - Vec3::new(0.0, 5.0, 0.0)).length() < 1e-6);
    }

    #[test]
    fn the_listener_s_frame_turns_with_it_and_never_scales() {
        // Yawed a quarter turn left: its right is world −Z. Scaled by 4,
        // which must not shrink the metres it hears.
        let mut world = World::new();
        spawn_3d(
            &mut world,
            Transform3D::from_translation(Vec3::new(1.0, 0.0, 0.0))
                .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2))
                .with_scale(Vec3::splat(4.0)),
        );
        let ears = ears_3d(&world).expect("there is one");
        let right = ears.local(Vec3::new(1.0, 0.0, -2.0));
        assert!(
            (right - Vec3::new(2.0, 0.0, 0.0)).length() < 1e-5,
            "{right}"
        );
        let ahead = ears.local(Vec3::new(-2.0, 0.0, 0.0));
        assert!(
            (ahead - Vec3::new(0.0, 0.0, -3.0)).length() < 1e-5,
            "{ahead}"
        );
    }

    #[test]
    fn a_collapsed_listener_faces_down_world_minus_z() {
        let mut world = World::new();
        spawn_3d(
            &mut world,
            Transform3D::default()
                .with_rotation(Quat::from_rotation_y(1.0))
                .with_scale(Vec3::ZERO),
        );
        let ears = ears_3d(&world).expect("there is one");
        assert_eq!(ears.rotation, Quat::IDENTITY);
        assert!((ears.local(Vec3::X) - Vec3::X).length() < 1e-6);
    }

    #[test]
    fn a_listener_turned_by_a_nan_hears_from_nowhere() {
        // Not as if unturned: ears that point nowhere hear nothing.
        let mut world = World::new();
        spawn_3d(
            &mut world,
            Transform3D::default().with_rotation(Quat::from_xyzw(f32::NAN, 0.0, 0.0, 1.0)),
        );
        let ears = ears_3d(&world).expect("still the 3D listener");
        assert!(ears.position.is_nan());
        assert!(ears.local(Vec3::X).is_nan());
    }

    #[test]
    fn a_despawned_listener_leaves_no_ears() {
        let mut world = World::new();
        let entity = spawn_3d(&mut world, Transform3D::default());
        assert!(ears_3d(&world).is_some());
        world.despawn(entity);
        assert_eq!(ears_3d(&world), None);
    }
}
