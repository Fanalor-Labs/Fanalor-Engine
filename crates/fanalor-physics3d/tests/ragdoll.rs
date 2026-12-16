//! A ragdoll's parts against what they belong to (stage 177a): spawned
//! inside their owner's capsule, they are not thrown out of it, though a
//! stranger's capsule shoves them; and a character walks through a part as
//! if it were not there, a camera's arm past one, and a part's sweep
//! through its owner — but never through a floor its model shares a root
//! with.

mod common;

use common::{Scene, DT};
use fanalor_ecs::Entity;
use fanalor_physics3d::move_and_slide;
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::set_parent;
use fanalor_scene::{CharacterBody3D, Collider3D, ColliderShape3D, RagdollPart3D, Transform3D};

/// A capsule character with its feet at `feet`, a model under it: what a
/// ragdoll's owner is.
fn character(scene: &mut Scene, feet: Vec3) -> (Entity, Entity) {
    let skin = CharacterBody3D::default().skin;
    let body = scene.spawn(Transform3D::from_translation(feet + Vec3::Y * (0.9 + skin)));
    scene.world.insert(
        body,
        Collider3D::new(ColliderShape3D::Capsule {
            half_height: 0.9,
            radius: 0.3,
        }),
    );
    scene.world.insert(body, CharacterBody3D::default());
    let model = scene.spawn(Transform3D::from_translation(Vec3::new(0.0, -0.9, 0.0)));
    set_parent(&mut scene.world, model, body).expect("a plain reparent");
    // The model's own collider, a hat, as a model's `-col` meshes are.
    let hat = scene.spawn(Transform3D::from_translation(Vec3::new(0.0, 1.7, 0.0)));
    scene.world.insert(hat, Collider3D::sphere(0.2));
    set_parent(&mut scene.world, hat, model).expect("a plain reparent");
    (body, model)
}

/// A 20 cm ball, a part of `owner`'s ragdoll, at `at`, weightless so only
/// a contact moves it.
fn part(scene: &mut Scene, owner: Entity, at: Vec3) -> Entity {
    let ball = scene.body(at, Collider3D::sphere(0.2), 2.0);
    scene
        .world
        .get_mut::<fanalor_scene::RigidBody3D>(ball)
        .expect("a body")
        .gravity_scale = 0.0;
    scene.world.insert(
        ball,
        RagdollPart3D {
            owner,
            joint: owner,
            offset: Vec3::ZERO,
            rotation: Default::default(),
            local: Transform3D::default(),
        },
    );
    ball
}

fn at(scene: &Scene, entity: Entity) -> Vec3 {
    scene
        .world
        .get::<Transform3D>(entity)
        .expect("a transform")
        .translation
}

#[test]
fn a_part_inside_its_owners_capsule_and_model_is_left_there() {
    let mut scene = Scene::sleepless();
    let (_, model) = character(&mut scene, Vec3::ZERO);
    // Inside the capsule, off its axis, and inside the hat.
    let mine = part(&mut scene, model, Vec3::new(0.1, 0.6, 0.0));
    let hatted = part(&mut scene, model, Vec3::new(0.05, 1.65, 0.0));
    // Another character's part, in the same place beside it: shoved out.
    let (_, stranger) = character(&mut scene, Vec3::new(5.0, 0.0, 0.0));
    let theirs = part(&mut scene, stranger, Vec3::new(0.1, 1.2, 0.0));
    scene.run(0.5);

    assert!((at(&scene, mine) - Vec3::new(0.1, 0.6, 0.0)).length() < 1e-6);
    assert!((at(&scene, hatted) - Vec3::new(0.05, 1.65, 0.0)).length() < 1e-6);
    assert!(
        (at(&scene, theirs) - Vec3::new(0.1, 1.2, 0.0)).length() > 0.1,
        "a stranger's capsule shoves it"
    );
}

#[test]
fn a_character_walks_through_a_part_as_if_it_were_not_there() {
    let mut scene = Scene::sleepless();
    scene.floor(20.0);
    let (walker, _) = character(&mut scene, Vec3::ZERO);
    let (_, lying) = character(&mut scene, Vec3::new(0.0, 0.0, -10.0));
    // A part of someone else's ragdoll lying across the walker's path.
    let ball = part(&mut scene, lying, Vec3::new(2.0, 0.25, 0.0));
    let start = at(&scene, walker);
    for _ in 0..120 {
        move_and_slide(
            &mut scene.world,
            &scene.physics,
            walker,
            Vec3::new(2.0, -1.0, 0.0),
            DT,
        )
        .expect("a character");
        scene.step();
    }
    let walked = at(&scene, walker) - start;
    assert!((walked.x - 4.0).abs() < 1e-4, "walked {walked}");
    assert!(
        (at(&scene, ball) - Vec3::new(2.0, 0.25, 0.0)).length() > 0.1,
        "the walker's capsule shoves the part aside"
    );
}

/// A 3 cm ball, weightless, fast: a hand flung by a fall.
fn flung(scene: &mut Scene, owner: Entity, at: Vec3, velocity: Vec3) -> Entity {
    let ball = part(scene, owner, at);
    scene.world.insert(ball, Collider3D::sphere(0.03));
    scene.body_mut(ball).velocity = velocity;
    ball
}

#[test]
fn a_fast_part_is_swept_through_its_owners_capsule_not_stopped_on_it() {
    let mut scene = Scene::sleepless();
    let (_, model) = character(&mut scene, Vec3::ZERO);
    let (_, stranger) = character(&mut scene, Vec3::new(0.0, 0.0, -10.0));
    // 1 m from the capsule's axis, at 30 m/s across it: half a metre a
    // step, the continuous sweep's to stop.
    let mine = flung(
        &mut scene,
        model,
        Vec3::new(1.0, 0.9, 0.0),
        Vec3::new(-30.0, 0.0, 0.0),
    );
    let theirs = flung(
        &mut scene,
        stranger,
        Vec3::new(1.0, 1.0, 0.0),
        Vec3::new(-30.0, 0.0, 0.0),
    );
    scene.run(0.2);
    assert!(
        at(&scene, mine).x < -3.0,
        "its own capsule let it through: {}",
        at(&scene, mine)
    );
    assert!(
        at(&scene, theirs).x > 0.25,
        "a stranger's stopped it: {}",
        at(&scene, theirs)
    );
}

#[test]
fn a_part_lands_on_a_floor_that_shares_its_models_grouping_root() {
    let mut scene = Scene::sleepless();
    // "Level" holds the floor and a model with no body of its own.
    let level = scene.spawn(Transform3D::default());
    let floor = scene.floor(10.0);
    set_parent(&mut scene.world, floor, level).expect("a plain reparent");
    let model = scene.spawn(Transform3D::default());
    set_parent(&mut scene.world, model, level).expect("a plain reparent");
    let hat = scene.spawn(Transform3D::from_translation(Vec3::new(0.0, 1.7, 0.0)));
    scene.world.insert(hat, Collider3D::sphere(0.2));
    set_parent(&mut scene.world, hat, model).expect("a plain reparent");
    let falling = part(&mut scene, model, Vec3::new(2.0, 0.5, 0.0));
    scene.body_mut(falling).gravity_scale = 1.0;
    let hatted = part(&mut scene, model, Vec3::new(0.05, 1.65, 0.0));
    scene.run(1.0);
    let landed = at(&scene, falling);
    assert!((landed.y - 0.2).abs() < 0.02, "on the floor at {landed}");
    assert!(
        (at(&scene, hatted) - Vec3::new(0.05, 1.65, 0.0)).length() < 1e-6,
        "still not thrown out of the model's own hat"
    );
}

#[test]
fn a_camera_arm_passes_a_part_over_its_pivot() {
    use fanalor_physics3d::SpringArm;
    use fanalor_scene::camera_rig::ArmCast;

    let mut scene = Scene::sleepless();
    let (_, model) = character(&mut scene, Vec3::new(0.0, 0.0, -10.0));
    // A chest part lying over where the arm starts.
    part(&mut scene, model, Vec3::new(0.0, 2.0, 0.4));
    // And a plain ball beside it, further along another arm.
    let plain = scene.body(Vec3::new(5.0, 2.0, 0.4), Collider3D::sphere(0.2), 1.0);
    scene.body_mut(plain).gravity_scale = 0.0;
    scene.step();
    let arm = SpringArm::new(&scene.physics);
    let pivot = Vec3::new(0.0, 2.0, 0.0);
    let length = arm.cast(&scene.world, pivot, pivot + Vec3::Z * 4.0, 0.2, &[]);
    assert!(
        (length - 4.0).abs() < 1e-5,
        "the part shortened it to {length}"
    );
    let beside = Vec3::new(5.0, 2.0, 0.0);
    let blocked = arm.cast(&scene.world, beside, beside + Vec3::Z * 4.0, 0.2, &[]);
    assert!(blocked < 0.1, "a plain body still stops it: {blocked}");
}
