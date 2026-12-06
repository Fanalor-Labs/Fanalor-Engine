//! 3D netplay end to end (stage 156): a headless server and two headless
//! clients over conditioned links — latency, jitter and loss both ways.
//! A 3D mover is drawn smoothly on both clients, each client predicts its
//! own `CharacterBody3D` walked by `move_and_slide` and is corrected when
//! the server moves it alone, and a rotation that only changed sign is
//! not sent again.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use fanalor_core::net::{Conditioned, LinkConditions, MemoryNetwork, NetConfig, NetEvent, PeerId};
use fanalor_core::physics3d::move_and_slide;
use fanalor_core::replication::{NetOwner, Prediction, ReplicationConfig};
use fanalor_core::{App, Headless, Net};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{
    CharacterBody3D, Collider3D, ColliderShape3D, ComponentRegistry, Replicated, SceneId,
    Transform3D,
};
use fanalor_testkit::rotation_apart;
use serde::{Deserialize, Serialize};

const FRAME: f32 = 1.0 / 60.0;
/// Metres per server tick along the mover's path, radians per tick about
/// its axis.
const PACE: f32 = 0.05;
const TURN: f32 = 0.03;
/// The characters' walk, metres a second.
const SPEED: f32 = 2.0;
/// The capsule's half height (caps included) and radius.
const HALF_HEIGHT: f32 = 0.9;
const RADIUS: f32 = 0.3;

/// 40 ms each way, 5 ms of jitter (so reordered), 1 % lost.
fn conditions() -> LinkConditions {
    LinkConditions {
        latency: Duration::from_millis(40),
        jitter: Duration::from_millis(5),
        loss: 0.01,
        duplicate: 0.0,
        bandwidth: 0,
    }
}

/// The mover at `tick`: along (1, 0.25, −1), turned about a tilted axis
/// by the same parameter, so its rotation uses every component.
fn along(tick: u32) -> Transform3D {
    let s = tick as f32;
    Transform3D::from_translation(Vec3::new(1.0, 0.25, -1.0) * s * PACE + Vec3::Y * 4.0)
        .with_rotation(Quat::from_axis_angle(
            Vec3::new(0.3, 1.0, 0.2).normalize(),
            s * TURN,
        ))
}

/// What a player holds: a direction on X and Z.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
struct Stick {
    x: i8,
    z: i8,
}

/// The registry both ends share: the character's body and collider
/// replicated too, so a client's copy is a character it can move — and a
/// correction brings its `CharacterBody3D` back with an empty contact.
fn registry() -> ComponentRegistry {
    let mut registry = ComponentRegistry::with_defaults();
    registry
        .replicate::<CharacterBody3D>()
        .expect("registered by default");
    registry
        .replicate::<Collider3D>()
        .expect("registered by default");
    registry
}

/// The level, loaded on every end: a floor whose top is at y = 0.
fn level(world: &mut World) {
    let floor = world.spawn();
    world.insert(floor, SceneId::new());
    world.insert(
        floor,
        Transform3D::from_translation(Vec3::new(0.0, -0.5, 0.0)),
    );
    world.insert(floor, Collider3D::cuboid(Vec3::new(100.0, 0.5, 100.0)));
}

/// The walk both ends run: the stick at `SPEED`, falling at a fixed rate,
/// slid along the floor.
fn walk(
    world: &mut World,
    physics: &fanalor_core::physics3d::PhysicsWorld3D,
    entity: Entity,
    stick: &Stick,
    step: f32,
) {
    let velocity =
        Vec3::new(f32::from(stick.x), 0.0, f32::from(stick.z)) * SPEED + Vec3::new(0.0, -2.0, 0.0);
    move_and_slide(world, physics, entity, velocity, step);
}

fn copy(world: &World, id: SceneId) -> Option<Entity> {
    world
        .query::<SceneId>()
        .find(|(_, other)| **other == id)
        .map(|(entity, _)| entity)
}

fn transform(world: &World, entity: Entity) -> Transform3D {
    *world.get::<Transform3D>(entity).expect("a 3D transform")
}

struct Client {
    headless: Headless,
    prediction: Rc<RefCell<Prediction<Stick>>>,
}

fn client(
    network: &MemoryNetwork,
    seed: u64,
    address: fanalor_core::net::Address,
    stick: Stick,
) -> Client {
    let prediction = Rc::new(RefCell::new(Prediction::<Stick>::new()));
    let predicted = prediction.clone();
    let mut headless = Headless::new(
        App::default()
            .with_registry(registry())
            .with_replication(ReplicationConfig::default())
            .with_fixed_update(move |tick| {
                let physics = tick.physics_3d;
                tick.predict(
                    &mut predicted.borrow_mut(),
                    stick,
                    |world, entity, stick, step| {
                        walk(world, physics, entity, stick, step);
                    },
                );
            }),
    );
    level(headless.world_mut());
    headless.net_mut().join_on(
        Conditioned::new(network.endpoint(), conditions(), seed),
        address,
        NetConfig::default(),
    );
    Client {
        headless,
        prediction,
    }
}

#[test]
fn two_clients_draw_a_3d_mover_smoothly_and_predict_their_own_characters() {
    let network = MemoryNetwork::new();
    let server_transport = Conditioned::new(network.endpoint(), conditions(), 1);
    let address = server_transport.inner().address();
    let moving = Rc::new(Cell::new(true));
    let still = moving.clone();
    let joined = Rc::new(Cell::new(0u32));
    let count = joined.clone();
    let mut server = Headless::new(
        App::default()
            .with_registry(registry())
            .with_replication(ReplicationConfig {
                // A snapshot every other tick: a copy snapped to each would
                // stand still every other frame.
                snapshot_interval: 2,
                ..ReplicationConfig::default()
            })
            .with_update(move |tick| {
                for event in tick.net.events().to_vec() {
                    if let NetEvent::Connected(peer) = event {
                        // Ten metres apart, walking apart: neither meets
                        // the other.
                        let side = if count.get() == 0 { -5.0 } else { 5.0 };
                        count.set(count.get() + 1);
                        let world = &mut *tick.world;
                        let player = world.spawn();
                        world.insert(player, SceneId::new());
                        world.insert(
                            player,
                            Transform3D::from_translation(Vec3::new(
                                side,
                                HALF_HEIGHT + CharacterBody3D::default().skin,
                                0.0,
                            )),
                        );
                        world.insert(
                            player,
                            Collider3D::new(ColliderShape3D::Capsule {
                                half_height: HALF_HEIGHT,
                                radius: RADIUS,
                            }),
                        );
                        world.insert(player, CharacterBody3D::default());
                        world.insert(player, Replicated::with_priority(4.0));
                        world.insert(player, NetOwner(peer));
                    }
                }
            })
            .with_fixed_update(move |tick| {
                let now = tick
                    .net
                    .replication()
                    .and_then(|r| r.server())
                    .map(|s| s.tick());
                if let (Some(now), true) = (now, still.get()) {
                    let movers: Vec<Entity> = tick
                        .world
                        .query::<Replicated>()
                        .filter(|(e, _)| tick.world.get::<NetOwner>(*e).is_none())
                        .map(|(e, _)| e)
                        .collect();
                    for entity in movers {
                        tick.world.insert(entity, along(now));
                    }
                }
                let players: Vec<(Entity, PeerId)> = tick
                    .world
                    .query::<NetOwner>()
                    .map(|(entity, owner)| (entity, owner.0))
                    .collect();
                let physics = tick.physics_3d;
                for (entity, peer) in players {
                    if let Some(stick) = tick.net.input::<Stick>(peer) {
                        walk(tick.world, physics, entity, &stick, tick.delta);
                    }
                }
            }),
    );
    level(server.world_mut());
    server
        .net_mut()
        .host_on(server_transport, NetConfig::default());
    let mover = server.world_mut().spawn();
    let id = SceneId::new();
    server.world_mut().insert(mover, id);
    server.world_mut().insert(mover, Replicated::default());
    server.world_mut().insert(mover, along(0));

    let mut clients = [
        client(&network, 2, address, Stick { x: -1, z: 0 }),
        client(&network, 3, address, Stick { x: 1, z: 0 }),
    ];
    let mut drawn: [Vec<Transform3D>; 2] = [Vec::new(), Vec::new()];
    for frame in 0..360 {
        server.step(1, FRAME);
        for (n, client) in clients.iter_mut().enumerate() {
            client.headless.step(1, FRAME);
            if frame >= 180 {
                let world = client.headless.world();
                let seen = copy(world, id).expect("the client has the mover");
                drawn[n].push(transform(world, seen));
            }
        }
    }

    // Both drawn moving every frame by about the server's pace, on its
    // path, turned as far as they have come along it.
    let step = (along(1).translation - along(0).translation).length();
    for (n, frames) in drawn.iter().enumerate() {
        for pair in frames.windows(2) {
            let moved = (pair[1].translation - pair[0].translation).length();
            assert!(
                moved > step * 0.4 && moved < step * 1.6,
                "client {n}: a frame moved {moved} m; the server's step is {step} m"
            );
        }
        for t in frames {
            let s = (t.translation.x / PACE).max(0.0);
            let expected = along(0)
                .with_rotation(Quat::from_axis_angle(
                    Vec3::new(0.3, 1.0, 0.2).normalize(),
                    s * TURN,
                ))
                .rotation;
            assert!(
                (t.translation - along(0).translation - Vec3::new(1.0, 0.25, -1.0) * s * PACE)
                    .length()
                    < 1e-3,
                "client {n}: {} is off the path",
                t.translation
            );
            let off = rotation_apart(t.rotation, expected);
            assert!(off < 3e-4, "client {n}: turned {off} rad off its position");
        }
    }

    // Each predicted its own character: on the floor, walking, and the
    // server agreeing with every step (a correction moved it under a
    // tenth of a millimetre) — the replay began from the contact
    // re-derived where the server had it.
    for (n, client) in clients.iter().enumerate() {
        let stats = client.prediction.borrow().stats();
        assert!(stats.corrections > 60, "client {n}: {stats:?}");
        assert!(stats.max_error < 1e-4, "client {n}: {stats:?}");
        let mine = client.prediction.borrow().entity().expect("predicting");
        let body = client
            .headless
            .world()
            .get::<CharacterBody3D>(mine)
            .expect("its character, replicated");
        assert!(body.is_on_floor(), "client {n}");
        // The other client's character is drawn here too.
        assert_eq!(
            client.headless.world().query::<CharacterBody3D>().count(),
            2,
            "client {n}"
        );
    }

    // The server pushes the first client's character half a metre along
    // +z alone: the client is corrected to it, and measures the push.
    let peer = clients[0].headless.net().local_id().expect("joined");
    let theirs = Net::owned_by(server.world(), peer).expect("the server's copy");
    let mut pushed = transform(server.world(), theirs);
    pushed.translation.z += 0.5;
    server.world_mut().insert(theirs, pushed);
    moving.set(false);
    for _ in 0..60 {
        server.step(1, FRAME);
        for client in &mut clients {
            client.headless.step(1, FRAME);
        }
    }
    let mine = clients[0].prediction.borrow().entity().expect("predicting");
    let z = transform(clients[0].headless.world(), mine).translation.z;
    assert!((z - 0.5).abs() < 1e-4, "the server wins: z = {z}");
    let max = clients[0].prediction.borrow().stats().max_error;
    assert!(
        (max - 0.5).abs() < 1e-2,
        "a 0.5 m correction measured as {max} m"
    );
    assert!(clients[1].prediction.borrow().stats().max_error < 1e-4);
}

#[test]
fn a_rotation_that_only_changed_sign_is_not_sent_again() {
    let network = MemoryNetwork::new();
    let server_transport = Conditioned::new(network.endpoint(), LinkConditions::default(), 1);
    let address = server_transport.inner().address();
    let flip = Rc::new(Cell::new(false));
    let flipping = flip.clone();
    let turn = Quat::from_axis_angle(Vec3::new(1.0, 2.0, 3.0).normalize(), 0.8);
    let mut server = Headless::new(
        App::default()
            .with_replication(ReplicationConfig::default())
            .with_fixed_update(move |tick| {
                let movers: Vec<Entity> =
                    tick.world.query::<Replicated>().map(|(e, _)| e).collect();
                for entity in movers {
                    if let Some(t) = tick.world.get_mut::<Transform3D>(entity) {
                        // The same rotation, its sign flipped every tick —
                        // or turned a hair, once asked.
                        t.rotation = if flipping.get() {
                            Quat::from_rotation_y(1e-3) * turn
                        } else {
                            -t.rotation
                        };
                    }
                }
            }),
    );
    server
        .net_mut()
        .host_on(server_transport, NetConfig::default());
    let mut client = Headless::new(App::default().with_replication(ReplicationConfig::default()));
    client.net_mut().join_on(
        Conditioned::new(network.endpoint(), LinkConditions::default(), 2),
        address,
        NetConfig::default(),
    );
    let entity = server.world_mut().spawn();
    server.world_mut().insert(entity, SceneId::new());
    server.world_mut().insert(entity, Replicated::default());
    server
        .world_mut()
        .insert(entity, Transform3D::default().with_rotation(turn));

    let bytes = |server: &Headless| {
        let replication = server.net().replication().and_then(|r| r.server());
        let peer = replication
            .and_then(|r| r.clients().next())
            .expect("a client");
        replication
            .and_then(|r| r.stats(peer))
            .expect("its stats")
            .snapshot_bytes
    };
    for _ in 0..60 {
        server.step(1, FRAME);
        client.step(1, FRAME);
    }
    // Every snapshot from here on is the bare header: the flip is no change.
    let mut idle = Vec::new();
    for _ in 0..60 {
        server.step(1, FRAME);
        client.step(1, FRAME);
        idle.push(bytes(&server));
    }
    let header = idle[0];
    assert!(idle.iter().all(|&b| b == header), "{idle:?}");
    // A real turn of a milliradian is sent: the entity's update, its 23
    // bytes and their framing.
    flip.set(true);
    server.step(1, FRAME);
    let turned = bytes(&server);
    assert!(
        turned >= header + 23,
        "a turn is sent: {turned} bytes against {header}"
    );
}
