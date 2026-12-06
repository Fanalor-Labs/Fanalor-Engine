//! A predicted character's contact across a correction (stage 156, found
//! at 152's review), in both dimensions: walking down a slope only the
//! snap keeps it on, its body replicated — so each correction puts it back
//! with the contact a file or a snapshot carries, which is none. Its
//! contact is re-derived where the server had it before the replay, so
//! the replay snaps exactly as the server's step did, and the server
//! agrees with every prediction.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use fanalor_core::net::{Conditioned, LinkConditions, MemoryNetwork, NetConfig, NetEvent, PeerId};
use fanalor_core::replication::{NetOwner, Prediction, PredictionStats, ReplicationConfig};
use fanalor_core::{App, Headless, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::{
    CharacterBody2D, CharacterBody3D, Collider2D, Collider3D, ColliderShape3D, ComponentRegistry,
    Replicated, SceneId, Transform2D, Transform3D,
};

const FRAME: f32 = 1.0 / 60.0;
/// The slope, and the walk down it: faster across than the fall keeps up
/// with, so only the snap keeps the character on it.
const DEGREES: f32 = 30.0;
const WALK: f32 = 4.0;
const FALL: f32 = 1.0;

fn link(seed: u64, network: &MemoryNetwork) -> Conditioned<fanalor_core::net::MemoryTransport> {
    Conditioned::new(
        network.endpoint(),
        LinkConditions {
            latency: Duration::from_millis(50),
            jitter: Duration::ZERO,
            loss: 0.0,
            duplicate: 0.0,
            bandwidth: 0,
        },
        seed,
    )
}

/// One dimension's level, character and walk.
trait Dimension: 'static {
    /// The registry both ends share, the character's body replicated.
    fn registry() -> ComponentRegistry;
    /// The slope, on every end.
    fn level(world: &mut World);
    /// The server's character, a little above the slope.
    fn character(world: &mut World) -> Entity;
    /// One step: `across` metres a second down the slope (none standing),
    /// falling at `FALL`.
    fn walk(
        world: &mut World,
        physics: &fanalor_core::physics3d::PhysicsWorld3D,
        entity: Entity,
        across: f32,
        step: f32,
    );
    /// Whether `entity` stands on a floor.
    fn on_floor(world: &World, entity: Entity) -> bool;
}

struct D2;

impl Dimension for D2 {
    fn registry() -> ComponentRegistry {
        let mut registry = ComponentRegistry::with_defaults();
        registry.replicate::<CharacterBody2D>().expect("registered");
        registry.replicate::<Collider2D>().expect("registered");
        registry
    }

    fn level(world: &mut World) {
        let slope = world.spawn();
        world.insert(slope, SceneId::new());
        world.insert(
            slope,
            Transform2D::from_translation(Vec2::ZERO).with_rotation(DEGREES.to_radians()),
        );
        world.insert(
            slope,
            Collider2D::Box {
                half_extents: Vec2::new(40.0, 0.5),
            },
        );
    }

    fn character(world: &mut World) -> Entity {
        let entity = world.spawn();
        world.insert(entity, Transform2D::from_translation(Vec2::new(10.0, 7.0)));
        world.insert(
            entity,
            Collider2D::Box {
                half_extents: Vec2::splat(0.25),
            },
        );
        world.insert(entity, CharacterBody2D::default());
        entity
    }

    fn walk(
        world: &mut World,
        _: &fanalor_core::physics3d::PhysicsWorld3D,
        entity: Entity,
        across: f32,
        step: f32,
    ) {
        fanalor_core::move_and_slide(world, entity, Vec2::new(-across, -FALL), step);
    }

    fn on_floor(world: &World, entity: Entity) -> bool {
        world
            .get::<CharacterBody2D>(entity)
            .is_some_and(CharacterBody2D::is_on_floor)
    }
}

struct D3;

impl Dimension for D3 {
    fn registry() -> ComponentRegistry {
        let mut registry = ComponentRegistry::with_defaults();
        registry.replicate::<CharacterBody3D>().expect("registered");
        registry.replicate::<Collider3D>().expect("registered");
        registry
    }

    fn level(world: &mut World) {
        let turn = Quat::from_rotation_z(DEGREES.to_radians());
        let slope = world.spawn();
        world.insert(slope, SceneId::new());
        world.insert(
            slope,
            Transform3D::from_translation(turn * Vec3::new(0.0, -0.5, 0.0)).with_rotation(turn),
        );
        world.insert(slope, Collider3D::cuboid(Vec3::new(40.0, 0.5, 5.0)));
    }

    fn character(world: &mut World) -> Entity {
        let entity = world.spawn();
        world.insert(
            entity,
            Transform3D::from_translation(Vec3::new(10.0, 7.5, 0.0)),
        );
        world.insert(
            entity,
            Collider3D::new(ColliderShape3D::Capsule {
                half_height: 0.9,
                radius: 0.3,
            }),
        );
        world.insert(entity, CharacterBody3D::default());
        entity
    }

    fn walk(
        world: &mut World,
        physics: &fanalor_core::physics3d::PhysicsWorld3D,
        entity: Entity,
        across: f32,
        step: f32,
    ) {
        fanalor_core::physics3d::move_and_slide(
            world,
            physics,
            entity,
            Vec3::new(-across, -FALL, 0.0),
            step,
        );
    }

    fn on_floor(world: &World, entity: Entity) -> bool {
        world
            .get::<CharacterBody3D>(entity)
            .is_some_and(CharacterBody3D::is_on_floor)
    }
}

/// The input: walking or not.
type Walking = bool;

/// How fast `walking` walks: standing falls into the slope, held by it.
fn across(walking: Walking) -> f32 {
    if walking {
        WALK
    } else {
        0.0
    }
}

fn simulate<D: Dimension>(
    tick: &mut Tick<'_>,
    prediction: &mut Prediction<Walking>,
    walking: Walking,
) {
    let physics = tick.physics_3d;
    tick.predict(prediction, walking, |world, entity, walking, step| {
        D::walk(world, physics, entity, across(*walking), step);
    });
}

/// Plays a server and a client for four seconds: two settling on the
/// slope, two walking down it. Answers the client's prediction stats, the
/// largest correction over the walk, and whether its character was on the
/// floor after every step of it.
fn play<D: Dimension>() -> (PredictionStats, f32, bool) {
    let network = MemoryNetwork::new();
    let server_transport = link(1, &network);
    let address = server_transport.inner().address();
    let mut server = Headless::new(
        App::default()
            .with_registry(D::registry())
            .with_replication(ReplicationConfig::default())
            .with_update(|tick| {
                for event in tick.net.events().to_vec() {
                    if let NetEvent::Connected(peer) = event {
                        let player = D::character(tick.world);
                        tick.world.insert(player, SceneId::new());
                        tick.world.insert(player, Replicated::with_priority(4.0));
                        tick.world.insert(player, NetOwner(peer));
                    }
                }
            })
            .with_fixed_update(|tick| {
                let players: Vec<(Entity, PeerId)> = tick
                    .world
                    .query::<NetOwner>()
                    .map(|(entity, owner)| (entity, owner.0))
                    .collect();
                let physics = tick.physics_3d;
                for (entity, peer) in players {
                    if let Some(walking) = tick.net.input::<Walking>(peer) {
                        D::walk(tick.world, physics, entity, across(walking), tick.delta);
                    }
                }
            }),
    );
    D::level(server.world_mut());
    server
        .net_mut()
        .host_on(server_transport, NetConfig::default());

    let prediction = Rc::new(RefCell::new(Prediction::<Walking>::new()));
    let predicted = prediction.clone();
    let walking = Rc::new(std::cell::Cell::new(false));
    let walks = walking.clone();
    let mut client = Headless::new(
        App::default()
            .with_registry(D::registry())
            .with_replication(ReplicationConfig::default())
            .with_fixed_update(move |tick| {
                simulate::<D>(tick, &mut predicted.borrow_mut(), walks.get());
            }),
    );
    D::level(client.world_mut());
    client
        .net_mut()
        .join_on(link(2, &network), address, NetConfig::default());

    for _ in 0..120 {
        server.step(1, FRAME);
        client.step(1, FRAME);
    }
    let settled = prediction.borrow().entity().expect("predicting");
    assert!(D::on_floor(client.world(), settled), "landed on the slope");
    walking.set(true);
    let (mut always, mut worst) = (true, 0.0f32);
    let before = prediction.borrow().stats().corrections;
    for frame in 0..120 {
        server.step(1, FRAME);
        client.step(1, FRAME);
        let stats = prediction.borrow().stats();
        if frame >= 10 && stats.corrections > before {
            let mine = prediction.borrow().entity().expect("predicting");
            let on = D::on_floor(client.world(), mine);
            always &= on;
            worst = worst.max(stats.last_error);
        }
    }
    let stats = prediction.borrow().stats();
    (stats, worst, always)
}

#[test]
fn a_predicted_2d_character_walks_down_a_slope_and_the_server_agrees() {
    let (stats, worst, always) = play::<D2>();
    assert!(stats.corrections > 120, "{stats:?}");
    assert!(always, "on the slope after every step");
    assert!(worst < 1e-4, "a correction moved it {worst}: {stats:?}");
}

#[test]
fn a_predicted_3d_character_walks_down_a_slope_and_the_server_agrees() {
    let (stats, worst, always) = play::<D3>();
    assert!(stats.corrections > 120, "{stats:?}");
    assert!(always, "on the slope after every step");
    assert!(worst < 1e-4, "a correction moved it {worst}: {stats:?}");
}
