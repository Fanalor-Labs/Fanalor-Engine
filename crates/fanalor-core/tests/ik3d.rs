//! 3D IK in the frame (stage 176): solved after the steps, the pose blend
//! and the game's late turn, so a target placed on a falling body is
//! reached where the body is drawn that frame, not the frame after; and a
//! limb that cannot solve says so once and moves nothing.

use fanalor_core::{App, Game, Headless, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::hierarchy::{drawn_matrix_3d, set_drawn_world_transform_3d, set_parent};
use fanalor_scene::{Collider3D, LookAt3D, Name, RigidBody3D, SceneId, Transform3D, TwoBoneIk3D};

/// Not a multiple of the 60 Hz step, so most frames are drawn between two
/// ticks: what the blend is for.
const FRAME: f32 = 1.0 / 50.0;

fn spawn(world: &mut World, name: &str, transform: Transform3D) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Name::new(name));
    world.insert(entity, transform);
    entity
}

fn at(x: f32, y: f32, z: f32) -> Transform3D {
    Transform3D::from_translation(Vec3::new(x, y, z))
}

fn drawn(world: &World, entity: Entity) -> Vec3 {
    drawn_matrix_3d(world, entity).transform_point3(Vec3::ZERO)
}

/// A game whose late turn puts `goal` where `body` is drawn: what a game
/// placing a hand's target on a falling crate does.
struct Follow {
    body: Entity,
    goal: Entity,
}

impl Game for Follow {
    fn late_update(&mut self, tick: &mut Tick<'_>) {
        let place = Transform3D::from_translation(drawn(tick.world, self.body));
        set_drawn_world_transform_3d(tick.world, self.goal, &place);
    }
}

#[test]
fn a_target_on_a_falling_body_is_reached_in_the_frame_it_is_drawn_there() {
    let mut app = App::default();
    app.gravity_3d = Vec3::new(0.0, -9.81, 0.0);
    app.set_physics_interpolation(true);
    let world = &mut app.world;
    // A stand with an arm of 0.45 and 0.42 m hanging from it, and the
    // arm's goal beside it.
    let stand = spawn(world, "Stand", at(0.0, 2.0, 0.0));
    let shoulder = spawn(world, "Shoulder", at(0.0, 0.0, 0.0));
    let elbow = spawn(world, "Elbow", at(0.0, -0.45, 0.0));
    let hand = spawn(world, "Hand", at(0.0, -0.42, 0.0));
    let goal = spawn(world, "Goal", at(0.3, -0.5, 0.0));
    for (child, parent) in [
        (shoulder, stand),
        (elbow, shoulder),
        (hand, elbow),
        (goal, stand),
    ] {
        set_parent(world, child, parent).expect("a plain reparent");
    }
    world.insert(
        hand,
        TwoBoneIk3D {
            target: "Goal".to_owned(),
            ..TwoBoneIk3D::default()
        },
    );
    // A ball dropped from above it, falling past it within reach for a
    // while: fast enough by then that a frame late misses it by
    // centimetres.
    let ball = spawn(world, "Ball", at(0.5, 2.9, 0.2));
    world.insert(ball, Collider3D::sphere(0.05));
    world.insert(ball, RigidBody3D::new_dynamic(1.0));
    let mut session = Headless::new(app.with_game(Follow { body: ball, goal }));

    let mut reached = 0;
    let mut last = drawn(session.world(), ball);
    let mut between_ticks = 0;
    for frame in 0..40 {
        session.step(1, FRAME);
        let world = session.world();
        let ball_at = drawn(world, ball);
        let shoulder_at = drawn(world, shoulder);
        if ball_at.distance(shoulder_at) > 0.85 {
            continue; // Out of the arm's reach this frame.
        }
        let off = drawn(world, hand).distance(ball_at);
        assert!(off < 1e-4, "frame {frame}: the hand {off} m from the ball");
        // It moved since the last frame: a frame late would miss it.
        assert!(
            ball_at.distance(last) > 1e-3,
            "frame {frame}: the ball fell"
        );
        let tick = world.get::<Transform3D>(ball).expect("a ball").translation;
        if tick.distance(ball_at) > 1e-4 {
            between_ticks += 1;
        }
        last = ball_at;
        reached += 1;
    }
    assert!(reached >= 5, "reached in {reached} frames");
    assert!(between_ticks >= 2, "drawn between ticks in {between_ticks}");
}

/// A world with three limbs that cannot solve — one with no parent, one
/// with no grandparent, one whose target names nothing — and a look-at
/// whose target names nothing.
fn broken(world: &mut World) -> Vec<(Entity, Transform3D)> {
    let lone = spawn(world, "LoneTip", Transform3D::default());
    world.insert(lone, TwoBoneIk3D::default());
    let short_mid = spawn(world, "ShortMid", Transform3D::default());
    let short = spawn(world, "ShortTip", at(0.0, -0.4, 0.0));
    set_parent(world, short, short_mid).expect("a plain reparent");
    world.insert(short, TwoBoneIk3D::default());
    let root = spawn(world, "Root", Transform3D::default());
    let base = spawn(world, "Base", at(0.0, 1.0, 0.0));
    let mid = spawn(
        world,
        "Mid",
        at(0.0, -0.45, 0.0).with_rotation(Quat::from_rotation_x(0.3)),
    );
    let tip = spawn(world, "AimlessTip", at(0.0, -0.42, 0.0));
    for (child, parent) in [(base, root), (mid, base), (tip, mid)] {
        set_parent(world, child, parent).expect("a plain reparent");
    }
    world.insert(
        tip,
        TwoBoneIk3D {
            target: "nowhere".to_owned(),
            ..TwoBoneIk3D::default()
        },
    );
    let head = spawn(world, "BlindHead", at(0.0, 1.6, 0.0));
    set_parent(world, head, root).expect("a plain reparent");
    world.insert(
        head,
        LookAt3D {
            target: "nobody".to_owned(),
            ..LookAt3D::default()
        },
    );
    [lone, short_mid, short, root, base, mid, tip, head]
        .into_iter()
        .map(|e| (e, *world.get::<Transform3D>(e).expect("a joint")))
        .collect()
}

#[test]
fn a_limb_that_cannot_solve_says_so_once_in_600_frames_and_moves_nothing() {
    fanalor_core::logging::init_captured();
    let mut app = App::default();
    let before = broken(&mut app.world);
    let mut session = Headless::new(app);
    session.take_logs();
    session.step(600, 1.0 / 60.0);
    let said: Vec<String> = session
        .take_logs()
        .into_iter()
        .map(|line| line.message)
        .filter(|message| message.starts_with("IK on "))
        .collect();
    for name in ["LoneTip", "ShortTip", "AimlessTip", "BlindHead"] {
        let lines = said.iter().filter(|m| m.contains(name)).count();
        assert_eq!(lines, 1, "{name}: {said:#?}");
    }
    assert!(
        said.iter().any(|m| m.contains("no middle joint")),
        "{said:?}"
    );
    assert!(said.iter().any(|m| m.contains("no root joint")), "{said:?}");
    assert!(said.iter().any(|m| m.contains("target's path")), "{said:?}");
    for (entity, transform) in before {
        assert_eq!(
            session.world().get::<Transform3D>(entity),
            Some(&transform),
            "nothing moved"
        );
    }
}

#[test]
fn ik_waits_for_the_simulation() {
    // Authoring (the simulation off), a limb is drawn as it is: d148's rule.
    let mut app = App::default();
    let world = &mut app.world;
    let root = spawn(world, "Root", Transform3D::default());
    let base = spawn(world, "Base", at(0.0, 1.0, 0.0));
    let mid = spawn(world, "Mid", at(0.0, -0.45, 0.0));
    let tip = spawn(world, "Tip", at(0.0, -0.42, 0.0));
    let goal = spawn(world, "target", at(0.4, 0.6, 0.3));
    for (child, parent) in [(base, root), (mid, base), (tip, mid), (goal, root)] {
        set_parent(world, child, parent).expect("a plain reparent");
    }
    world.insert(tip, TwoBoneIk3D::default());
    let mut session = Headless::new(app);
    session.set_simulating(false);
    session.step(3, 1.0 / 60.0);
    assert!(drawn(session.world(), tip).distance(Vec3::new(0.0, 0.13, 0.0)) < 1e-5);
    session.set_simulating(true);
    session.step(1, 1.0 / 60.0);
    let goal_at = drawn(session.world(), goal);
    assert!(drawn(session.world(), tip).distance(goal_at) < 1e-4);
    // Paused, the solved pose stays drawn: nothing is put back.
    session.set_simulating(false);
    session.step(3, 1.0 / 60.0);
    assert!(drawn(session.world(), tip).distance(goal_at) < 1e-4);
}
