//! A target moving along x one metre a tick, recorded, and asked about.

use fanalor_render::glam::Vec3;
use fanalor_scene::{
    hierarchy, ColliderShape3D, LagCompensated, QueryFilter, RigidBody3D, SceneId, Transform3D,
};

use super::*;
use crate::PhysicsWorld3D;

/// A ray straight down through (x, ·, z), from above everything.
fn down_at(rewound: &Rewound3D<'_>, x: f32, z: f32) -> Option<Entity> {
    rewound
        .ray(Vec3::new(x, 10.0, z), Vec3::NEG_Y, 20.0, QueryFilter::new())
        .map(|hit| hit.entity)
}

fn spawn(world: &mut World, at: Vec3) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Transform3D::from_translation(at));
    entity
}

fn target(world: &mut World, x: f32) -> Entity {
    let entity = spawn(world, Vec3::new(x, 0.0, 0.0));
    world.insert(entity, Collider3D::cuboid(Vec3::splat(0.25)));
    world.insert(entity, LagCompensated);
    entity
}

fn move_to(world: &mut World, entity: Entity, x: f32) {
    if let Some(transform) = world.get_mut::<Transform3D>(entity) {
        transform.translation.x = x;
    }
}

/// A target at x = tick for ticks 1..=10, recorded each tick.
fn moving() -> (World, Entity, PoseHistory3D) {
    let mut world = World::new();
    let entity = target(&mut world, 0.0);
    let mut history = PoseHistory3D::new(60);
    for tick in 1..=10 {
        move_to(&mut world, entity, tick as f32);
        history.record(&world, tick);
    }
    (world, entity, history)
}

#[test]
fn a_ray_hits_the_past_pose_and_misses_the_present_one() {
    let (world, entity, history) = moving();
    let physics = PhysicsWorld3D::new();
    let past = history.rewound(&world, &physics, 4.0);
    assert_eq!(past.tick(), Some(4.0));
    assert_eq!(
        down_at(&past, 4.0, 0.0),
        Some(entity),
        "where it was at tick 4"
    );
    assert_eq!(down_at(&past, 10.0, 0.0), None, "not where it is now");
    let now = Rewound3D::live(&world, &physics);
    assert_eq!(down_at(&now, 4.0, 0.0), None);
    assert_eq!(down_at(&now, 10.0, 0.0), Some(entity));
    assert_eq!(
        world.get::<Transform3D>(entity).map(|t| t.translation.x),
        Some(10.0),
        "the world itself never moved"
    );
}

#[test]
fn between_two_ticks_the_pose_is_interpolated() {
    let (world, entity, history) = moving();
    let physics = PhysicsWorld3D::new();
    let past = history.rewound(&world, &physics, 6.5);
    let pose = past.pose(entity).expect("there then");
    assert!((pose.translation.x - 6.5).abs() < 1e-5, "{pose:?}");
    // A quarter of a metre either side of 6.5 is the box.
    assert_eq!(down_at(&past, 6.7, 0.0), Some(entity));
    assert_eq!(down_at(&past, 6.0, 0.0), None);
}

#[test]
fn a_compound_is_rewound_piece_by_piece_and_the_unmarked_stay_live() {
    let mut world = World::new();
    let physics = PhysicsWorld3D::new();
    // A marked body with a collider of its own and one on a child a metre
    // along +z: both are rewound with it.
    let body = target(&mut world, 0.0);
    world.insert(body, RigidBody3D::new_kinematic());
    let arm = spawn(&mut world, Vec3::new(0.0, 0.0, 1.0));
    world.insert(arm, Collider3D::cuboid(Vec3::splat(0.2)));
    hierarchy::set_parent(&mut world, arm, body).expect("a piece of the body");
    // An unmarked mover, read where it is now.
    let other = spawn(&mut world, Vec3::new(0.0, 0.0, 5.0));
    world.insert(other, Collider3D::cuboid(Vec3::splat(0.25)));
    let mut history = PoseHistory3D::new(60);
    for tick in 1..=10 {
        move_to(&mut world, body, tick as f32);
        move_to(&mut world, other, tick as f32);
        history.record(&world, tick);
    }
    let past = history.rewound(&world, &physics, 3.0);
    assert_eq!(down_at(&past, 3.0, 0.0), Some(body));
    assert_eq!(
        down_at(&past, 3.0, 1.0),
        Some(arm),
        "the child, with its body"
    );
    assert_eq!(down_at(&past, 10.0, 1.0), None);
    assert_eq!(down_at(&past, 10.0, 5.0), Some(other), "unmarked: now");
    assert_eq!(down_at(&past, 3.0, 5.0), None);
    let mut compensated: Vec<Entity> = past.compensated().collect();
    compensated.sort_unstable();
    let mut expected = vec![body, arm];
    expected.sort_unstable();
    assert_eq!(compensated, expected);
    // The hit names the body the piece moves with.
    let hit = past
        .ray(
            Vec3::new(3.0, 10.0, 1.0),
            Vec3::NEG_Y,
            20.0,
            QueryFilter::new(),
        )
        .expect("the arm");
    assert_eq!((hit.entity, hit.body), (arm, body));
}

/// A marked body's pieces change between ticks: one is added, one loses
/// its collider, one is taken off the body, and one sits two links down.
/// Each is rewound while it is under the body, and only then.
#[test]
fn pieces_added_to_or_taken_from_a_marked_body_are_rewound_while_on_it() {
    let mut world = World::new();
    let physics = PhysicsWorld3D::new();
    let body = target(&mut world, 0.0);
    let piece = |world: &mut World, parent: Entity, z: f32, collider: bool| {
        let entity = spawn(world, Vec3::new(0.0, 0.0, z));
        if collider {
            world.insert(entity, Collider3D::cuboid(Vec3::splat(0.2)));
        }
        hierarchy::set_parent(world, entity, parent).expect("a piece of the body");
        entity
    };
    // Two links down, through an entity with no collider of its own.
    let joint = piece(&mut world, body, 2.0, false);
    let hand = piece(&mut world, joint, 0.0, true);
    let shield = piece(&mut world, body, -1.0, true);
    let tail = piece(&mut world, body, -2.0, true);
    let mut arm = None;
    let mut history = PoseHistory3D::new(60);
    for tick in 1..=10 {
        move_to(&mut world, body, tick as f32);
        if tick == 6 {
            arm = Some(piece(&mut world, body, 1.0, true));
        }
        if tick == 9 {
            world.remove::<Collider3D>(shield);
        }
        history.record(&world, tick);
    }
    let arm = arm.expect("added at tick 6");
    hierarchy::clear_parent(&mut world, tail);
    let early = history.rewound(&world, &physics, 3.0);
    assert_eq!(down_at(&early, 3.0, 2.0), Some(hand), "two links down");
    assert_eq!(down_at(&early, 3.0, 1.0), None, "the arm: not on it yet");
    assert_eq!(down_at(&early, 10.0, 1.0), None, "nor where it is now");
    assert_eq!(
        down_at(&early, 3.0, -1.0),
        None,
        "the shield's collider: gone"
    );
    assert_eq!(down_at(&early, 0.0, -2.0), Some(tail), "off the body: live");
    assert_eq!(down_at(&early, 3.0, -2.0), None);
    let late = history.rewound(&world, &physics, 7.0);
    assert_eq!(down_at(&late, 7.0, 1.0), Some(arm), "on it since tick 6");
    let mut compensated: Vec<Entity> = late.compensated().collect();
    compensated.sort_unstable();
    let mut expected = vec![body, hand, arm];
    expected.sort_unstable();
    assert_eq!(compensated, expected);
}

#[test]
fn spawned_after_is_not_there_and_despawned_is_not_found() {
    let (mut world, entity, mut history) = moving();
    let physics = PhysicsWorld3D::new();
    let late = target(&mut world, 20.0);
    history.record(&world, 11);
    {
        let past = history.rewound(&world, &physics, 5.0);
        assert_eq!(down_at(&past, 20.0, 0.0), None, "not spawned yet");
        assert!(past.pose(late).is_none());
        let at_eleven = history.rewound(&world, &physics, 10.5);
        assert_eq!(
            down_at(&at_eleven, 20.0, 0.0),
            None,
            "recorded at 11, not at 10: not there between"
        );
    }
    world.despawn(entity);
    let past = history.rewound(&world, &physics, 5.0);
    assert_eq!(down_at(&past, 5.0, 0.0), None, "gone from every rewind");
}

#[test]
fn the_oldest_tick_clamps_and_the_newest_or_later_is_live() {
    let mut world = World::new();
    let physics = PhysicsWorld3D::new();
    let entity = target(&mut world, 0.0);
    let mut history = PoseHistory3D::new(4);
    assert!(
        history.rewound(&world, &physics, 1.0).tick().is_none(),
        "empty: live"
    );
    for tick in 1..=10 {
        move_to(&mut world, entity, tick as f32);
        history.record(&world, tick);
    }
    assert_eq!(
        (history.len(), history.oldest(), history.newest()),
        (4, Some(7), Some(10))
    );
    let far = history.rewound(&world, &physics, 2.0);
    assert_eq!(far.tick(), Some(7.0), "no earlier than the oldest held");
    assert_eq!(down_at(&far, 7.0, 0.0), Some(entity));
    assert!(history.rewound(&world, &physics, 10.0).tick().is_none());
    assert!(history.rewound(&world, &physics, 99.0).tick().is_none());
    assert!(history.rewound(&world, &physics, f64::NAN).tick().is_none());
    // A tick going back is a new session: the history starts again.
    history.record(&world, 3);
    assert_eq!((history.len(), history.oldest()), (1, Some(3)));
}

#[test]
fn the_shape_is_recorded_with_the_pose() {
    let mut world = World::new();
    let physics = PhysicsWorld3D::new();
    let entity = target(&mut world, 0.0);
    world.insert(entity, Collider3D::cuboid(Vec3::new(0.25, 2.0, 0.25)));
    let mut history = PoseHistory3D::new(60);
    history.record(&world, 1);
    history.record(&world, 2);
    // Crouched since: a short box now.
    world.insert(entity, Collider3D::cuboid(Vec3::splat(0.25)));
    history.record(&world, 3);
    let filter = QueryFilter::new;
    let head = |rewound: &Rewound3D<'_>| {
        rewound
            .ray(Vec3::new(-5.0, 1.5, 0.0), Vec3::X, 10.0, filter())
            .map(|hit| hit.entity)
    };
    assert_eq!(
        head(&history.rewound(&world, &physics, 1.0)),
        Some(entity),
        "tall then"
    );
    assert_eq!(head(&Rewound3D::live(&world, &physics)), None, "short now");
}

/// A collider unchanged since the last tick shares its copy, so a hull
/// is not cloned every tick; a changed one does not.
#[test]
fn an_unchanged_collider_is_kept_once() {
    let mut world = World::new();
    let entity = target(&mut world, 0.0);
    let hull = |height: f32| {
        Collider3D::new(ColliderShape3D::ConvexHull {
            points: vec![Vec3::ZERO, Vec3::X, Vec3::Z, Vec3::new(0.0, height, 0.0)],
        })
    };
    world.insert(entity, hull(1.0));
    let mut history = PoseHistory3D::new(60);
    history.record(&world, 1);
    history.record(&world, 2);
    world.insert(entity, hull(2.0));
    history.record(&world, 3);
    let kept = |tick: usize| Arc::clone(&history.entries[tick].poses[0].1);
    assert!(Arc::ptr_eq(&kept(0), &kept(1)), "unchanged: one copy");
    assert!(!Arc::ptr_eq(&kept(1), &kept(2)), "changed: its own");
    assert_eq!(*kept(2), hull(2.0));
}

#[test]
fn shape_casts_and_overlaps_read_the_past_too_and_hidden_is_found_by_none() {
    let (world, entity, history) = moving();
    let physics = PhysicsWorld3D::new();
    let ball = ColliderShape3D::Sphere { radius: 0.1 };
    let mut past = history.rewound(&world, &physics, 2.0);
    let cast = past
        .shape_cast(
            &ball,
            &Transform3D::from_translation(Vec3::new(2.0, 5.0, 0.0)),
            Vec3::new(0.0, -10.0, 0.0),
            QueryFilter::new(),
        )
        .expect("the box at x = 2");
    assert_eq!(cast.entity, entity);
    assert!((cast.distance - 4.65).abs() < 1e-3, "{cast:?}");
    let found = past.overlap(
        &ball,
        &Transform3D::from_translation(Vec3::new(2.0, 0.0, 0.0)),
        QueryFilter::new(),
    );
    assert_eq!(found, vec![entity]);
    assert!(past
        .overlap(
            &ball,
            &Transform3D::from_translation(Vec3::new(10.0, 0.0, 0.0)),
            QueryFilter::new(),
        )
        .is_empty());
    past.hide(entity);
    assert_eq!(down_at(&past, 2.0, 0.0), None);
    let mut live = Rewound3D::live(&world, &physics);
    live.hide(entity);
    assert_eq!(
        down_at(&live, 10.0, 0.0),
        None,
        "hidden from the live world too"
    );
}

#[test]
fn nothing_marked_records_empty_ticks() {
    let mut world = World::new();
    let physics = PhysicsWorld3D::new();
    let wall = spawn(&mut world, Vec3::ZERO);
    world.insert(wall, Collider3D::cuboid(Vec3::splat(0.25)));
    let mut history = PoseHistory3D::new(8);
    history.record(&world, 1);
    history.record(&world, 2);
    let past = history.rewound(&world, &physics, 1.0);
    assert_eq!(past.compensated().count(), 0);
    assert_eq!(
        down_at(&past, 0.0, 0.0),
        Some(wall),
        "the level, where it is"
    );
    assert_eq!(
        PoseHistory3D::covering(Duration::from_secs(1), 1.0 / 60.0).capacity(),
        61
    );
}
