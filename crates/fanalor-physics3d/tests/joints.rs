//! 3D joints (stage 153): a door stops at its hinge's limit, a motor turns
//! its wheel at its speed, a ball-joint chain hangs and settles, a slider
//! stops at both ends, a rope holds its length, a joint breaks once past
//! its force, and an entity despawned between steps joins nothing — each
//! with its tolerance. Beside them: a fixed joint holds a plank out level,
//! a ball's cone and twist hold, joined bodies pass through each other
//! unless asked, a hanging pendulum sleeps while a driven wheel does not,
//! and a sleeper wakes when the joint holding it goes.

mod common;

use common::*;
use fanalor_ecs::Entity;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{
    AngleLimit, Collider3D, Joint3D, JointKind3D, LinearMotor, Motor, SceneId, TranslationLimit,
};

/// `entity`'s identity, for a joint to name it.
fn id(scene: &Scene, entity: Entity) -> SceneId {
    *scene.world.get::<SceneId>(entity).expect("an identity")
}

/// `q`'s turn about the unit `axis`, in degrees.
fn twist_degrees(q: Quat, axis: Vec3) -> f32 {
    let along = Vec3::new(q.x, q.y, q.z).dot(axis);
    (2.0 * along.atan2(q.w)).to_degrees()
}

/// Where `anchor` on `entity` is in the world.
fn anchor_of(scene: &Scene, entity: Entity, anchor: Vec3) -> Vec3 {
    Joint3D::anchor_in_world(&scene.transform(entity), anchor)
}

/// A 1 m by 2 m door, 10 cm thick, hung by its left edge on a hinge to the
/// world along +Y with `limit`, given `spin` about the hinge.
fn door(scene: &mut Scene, limit: Option<AngleLimit>, spin: f32) -> Entity {
    let door = scene.body(
        Vec3::new(0.5, 1.0, 0.0),
        Collider3D::cuboid(Vec3::new(0.5, 1.0, 0.05)),
        20.0,
    );
    scene.body_mut(door).angular_velocity = Vec3::Y * spin;
    scene.body_mut(door).velocity = Vec3::NEG_Z * spin * 0.5;
    scene.world.insert(
        door,
        Joint3D {
            anchor_a: Vec3::new(-0.5, 0.0, 0.0),
            anchor_b: Vec3::new(0.0, 1.0, 0.0),
            kind: JointKind3D::Hinge {
                axis: Vec3::Y,
                limit,
                motor: None,
                spring: None,
            },
            ..Joint3D::default()
        },
    );
    door
}

#[test]
fn a_door_on_a_hinge_stops_at_its_limit_within_a_degree() {
    let mut scene = Scene::sleepless();
    let limit = AngleLimit {
        lower: 0.0,
        upper: 90f32.to_radians(),
    };
    let door = door(&mut scene, Some(limit), 3.0);
    let mut widest = 0.0_f32;
    for _ in 0..(3.0 / DT) as usize {
        scene.step();
        widest = widest.max(twist_degrees(scene.rotation(door), Vec3::Y));
    }
    let angle = twist_degrees(scene.rotation(door), Vec3::Y);
    assert!((angle - 90.0).abs() < 1.0, "the door stands at {angle}°");
    assert!(widest < 91.0, "it swung past the limit to {widest}°");
    // On its hinge all the while: the edge where it hangs did not move.
    let edge = anchor_of(&scene, door, Vec3::new(-0.5, 0.0, 0.0));
    assert!((edge - Vec3::Y).length() < 0.01, "the hinge parted: {edge}");
    // The axis held: the door still stands upright.
    let up = scene.rotation(door) * Vec3::Y;
    assert!(up.angle_between(Vec3::Y).to_degrees() < 1.0, "tilted: {up}");

    // Swung the other way, it stops at the lower limit.
    scene.body_mut(door).angular_velocity = Vec3::NEG_Y * 4.0;
    scene.run(3.0);
    let angle = twist_degrees(scene.rotation(door), Vec3::Y);
    assert!(
        angle.abs() < 1.0,
        "the door stands at {angle}° at the lower limit"
    );
}

#[test]
fn a_motorised_hinge_reaches_its_speed_within_two_percent() {
    let mut scene = Scene::sleepless();
    let speed = std::f32::consts::TAU;
    let wheel = scene.body(Vec3::new(0.0, 2.0, 0.0), Collider3D::sphere(0.5), 5.0);
    scene.world.insert(
        wheel,
        Joint3D {
            anchor_b: Vec3::new(0.0, 2.0, 0.0),
            kind: JointKind3D::Hinge {
                axis: Vec3::Z,
                limit: None,
                motor: Some(Motor {
                    speed,
                    max_torque: 50.0,
                }),
                spring: None,
            },
            ..Joint3D::default()
        },
    );
    scene.run(1.0);
    let spin = scene.body_mut(wheel).angular_velocity;
    assert!(
        (spin.z - speed).abs() < 0.02 * speed,
        "turning at {} rad/s for {speed}",
        spin.z
    );
    assert!(spin.truncate().length() < 0.02 * speed, "wobbling: {spin}");
    assert!(
        (scene.position(wheel) - Vec3::new(0.0, 2.0, 0.0)).length() < 0.01,
        "the axle sagged to {}",
        scene.position(wheel)
    );
}

#[test]
fn a_ball_joint_chain_hangs_and_settles() {
    // Awake throughout: a chain asleep is at rest by sleep's tolerance,
    // and this asks where the solver itself lets it come to rest.
    let mut scene = Scene::sleepless();
    let (links, half) = (6, 0.25_f32);
    let top = Vec3::new(0.0, 5.0, 0.0);
    let mut above: Option<Entity> = None;
    let mut chain = Vec::new();
    for index in 0..links {
        // Laid out sideways, so it swings down and has to settle.
        let at = top + Vec3::X * (half + index as f32 * 2.0 * half);
        let link = scene.body(at, Collider3D::cuboid(Vec3::new(half, 0.05, 0.05)), 1.0);
        // Air and the links' own rub: a chain hung from one pin swings for
        // minutes on nothing else.
        scene.body_mut(link).angular_damping = 1.0;
        scene.body_mut(link).linear_damping = 1.0;
        let joint = Joint3D {
            b: above.map(|above| id(&scene, above)),
            anchor_a: Vec3::new(-half, 0.0, 0.0),
            anchor_b: if above.is_some() {
                Vec3::new(half, 0.0, 0.0)
            } else {
                top
            },
            ..Joint3D::default()
        };
        scene.world.insert(link, joint);
        chain.push(link);
        above = Some(link);
    }
    scene.run(20.0);
    let bottom = *chain.last().expect("links");
    let tip = anchor_of(&scene, bottom, Vec3::new(half, 0.0, 0.0));
    let length = links as f32 * 2.0 * half;
    assert!(
        (tip - (top - Vec3::Y * length)).length() < 0.01 * length,
        "the chain's end hangs at {tip}, under {top} by {length} m"
    );
    for (index, &link) in chain.iter().enumerate() {
        let speed = scene.velocity(link).length();
        assert!(speed < 0.01, "link {index} still moving at {speed} m/s");
        if index > 0 {
            let gap = anchor_of(&scene, link, Vec3::new(-half, 0.0, 0.0))
                - anchor_of(&scene, chain[index - 1], Vec3::new(half, 0.0, 0.0));
            assert!(gap.length() < 0.01, "link {index} parted by {gap}");
        }
    }
}

#[test]
fn a_slider_stops_at_each_limit_within_a_centimetre() {
    let mut scene = Scene::sleepless();
    let slider = scene.body(
        Vec3::new(0.0, 1.0, 0.0),
        Collider3D::cuboid(Vec3::splat(0.2)),
        2.0,
    );
    let joint = |speed: f32| Joint3D {
        anchor_b: Vec3::new(0.0, 1.0, 0.0),
        kind: JointKind3D::Prismatic {
            axis: Vec3::X,
            limit: Some(TranslationLimit {
                lower: -0.5,
                upper: 1.0,
            }),
            motor: Some(LinearMotor {
                speed,
                max_force: 200.0,
            }),
            spring: None,
        },
        ..Joint3D::default()
    };
    scene.world.insert(slider, joint(1.5));
    scene.run(2.0);
    let at = scene.position(slider);
    assert!(
        (at.x - 1.0).abs() < 0.01,
        "driven out, stopped at x = {}",
        at.x
    );
    assert!(
        (at - Vec3::new(at.x, 1.0, 0.0)).length() < 0.01,
        "off its line: {at}"
    );
    let turned = scene.rotation(slider).angle_between(Quat::IDENTITY);
    assert!(turned.to_degrees() < 1.0, "turned {}°", turned.to_degrees());

    scene.world.insert(slider, joint(-1.5));
    scene.run(2.0);
    let at = scene.position(slider);
    assert!(
        (at.x + 0.5).abs() < 0.01,
        "driven back, stopped at x = {}",
        at.x
    );
}

#[test]
fn a_rope_holds_its_length_within_one_percent() {
    let mut scene = Scene::sleepless();
    let length = 2.0;
    let pivot = Vec3::new(0.0, 4.0, 0.0);
    // Taut and level with the pivot, so it swings on a full rope.
    let ball = scene.body(pivot + Vec3::X * length, Collider3D::sphere(0.1), 1.0);
    scene.world.insert(
        ball,
        Joint3D {
            anchor_b: pivot,
            kind: JointKind3D::rope(length),
            ..Joint3D::default()
        },
    );
    let (mut longest, mut shortest) = (0.0_f32, f32::MAX);
    for _ in 0..(5.0 / DT) as usize {
        scene.step();
        let now = (scene.position(ball) - pivot).length();
        longest = longest.max(now);
        shortest = shortest.min(now);
    }
    assert!(longest < length * 1.01, "stretched to {longest}");
    assert!(
        shortest > length * 0.99,
        "a swinging rope stays taut: {shortest}"
    );

    // Slack: a rope pushes nothing, so a ball tossed towards the pivot
    // comes closer than the rope's length.
    scene.body_mut(ball).velocity = (pivot - scene.position(ball)).normalize() * 3.0;
    let mut closest = f32::MAX;
    for _ in 0..20 {
        scene.step();
        closest = closest.min((scene.position(ball) - pivot).length());
    }
    assert!(closest < length * 0.9, "the rope held it out at {closest}");
}

#[test]
fn a_joint_breaks_past_its_force_once_and_one_under_it_holds() {
    let mut scene = Scene::sleepless();
    let hang = |scene: &mut Scene, x: f32, mass: f32| {
        let body = scene.body(Vec3::new(x, 2.0, 0.0), Collider3D::sphere(0.2), mass);
        scene.world.insert(
            body,
            Joint3D {
                anchor_b: Vec3::new(x, 2.0, 0.0),
                kind: JointKind3D::Fixed,
                break_force: Some(50.0),
                ..Joint3D::default()
            },
        );
        body
    };
    // 9.81 N and 98.1 N against a 50 N threshold.
    let light = hang(&mut scene, 0.0, 1.0);
    let heavy = hang(&mut scene, 3.0, 10.0);
    let mut broken = Vec::new();
    for _ in 0..60 {
        scene.step();
        broken.extend_from_slice(scene.physics.broken_joints());
    }
    assert_eq!(broken.len(), 1, "{broken:?}");
    let event = broken[0];
    assert_eq!((event.entity, event.a, event.b), (heavy, heavy, None));
    assert!(event.joined(heavy) && !event.joined(light));
    assert!(
        (event.force - 98.1).abs() < 0.05 * 98.1,
        "broke under {} N",
        event.force
    );
    assert!(scene.world.get::<Joint3D>(heavy).is_none(), "removed");
    assert!(scene.world.get::<Joint3D>(light).is_some(), "held");
    assert!(scene.position(heavy).y < 0.0, "fell once let go");
    assert!((scene.position(light).y - 2.0).abs() < 0.01);
}

#[test]
fn an_entity_despawned_between_steps_joins_nothing() {
    let mut scene = Scene::sleepless();
    let top = scene.body(Vec3::new(0.0, 3.0, 0.0), Collider3D::sphere(0.2), 1.0);
    scene.world.insert(
        top,
        Joint3D {
            anchor_b: Vec3::new(0.0, 3.0, 0.0),
            ..Joint3D::default()
        },
    );
    let bottom = scene.body(Vec3::new(0.0, 2.0, 0.0), Collider3D::sphere(0.2), 1.0);
    let rod = Joint3D {
        b: Some(id(&scene, top)),
        anchor_b: Vec3::new(0.0, -1.0, 0.0),
        ..Joint3D::default()
    };
    scene.world.insert(bottom, rod);
    // A joint on an entity of its own, to the bottom body.
    let holder = scene.world.spawn();
    scene.world.insert(
        holder,
        Joint3D {
            a: Some(id(&scene, bottom)),
            anchor_b: Vec3::new(0.0, 2.0, 0.0),
            kind: JointKind3D::Ball {
                axis: Vec3::NEG_Y,
                cone_limit: Some(0.3),
                twist_limit: None,
            },
            ..Joint3D::default()
        },
    );
    scene.run(0.5);

    // The body the rod holds to goes: the rod joins nothing, rather than
    // holding to the world.
    scene.world.despawn(top);
    scene.world.despawn(holder);
    for _ in 0..30 {
        scene.step();
    }
    assert!(
        scene.position(bottom).y < 1.5,
        "it fell: {}",
        scene.position(bottom)
    );
    assert!(scene.physics.broken_joints().is_empty());
    // And the body itself: nothing left to step it against.
    scene.world.despawn(bottom);
    scene.run(0.5);
}

#[path = "joints/collisions.rs"]
mod collisions;
#[path = "joints/holds.rs"]
mod holds;
#[path = "joints/sleeping.rs"]
mod sleeping;
