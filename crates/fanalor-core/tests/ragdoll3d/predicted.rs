//! Acceptance 6: a predicted client player (`predicted_contact.rs`' 3D
//! setup, on a flat floor) walks through a falling ragdoll on its layers —
//! a client's own, cosmetic, which its server never sees — and the server
//! agrees with every prediction.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use fanalor_core::net::{Conditioned, LinkConditions, MemoryNetwork, NetConfig, NetEvent, PeerId};
use fanalor_core::replication::{NetOwner, Prediction, ReplicationConfig};
use fanalor_core::{Headless, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{
    CharacterBody3D, Collider3D, ColliderShape3D, ComponentRegistry, Replicated, SceneId,
    Transform3D,
};

use crate::rig::{self, IDLE, STEP};

/// How fast the player walks along +X, and how fast it falls onto the floor.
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

/// Both ends' registry: the player's body replicated.
fn registry() -> ComponentRegistry {
    let mut registry = ComponentRegistry::with_defaults();
    registry.replicate::<CharacterBody3D>().expect("registered");
    registry.replicate::<Collider3D>().expect("registered");
    registry
}

/// The server's player: a capsule standing on the floor 1.5 m before the
/// ragdoll, on the line it walks.
fn player(world: &mut World) -> Entity {
    let entity = world.spawn();
    world.insert(
        entity,
        Transform3D::from_translation(Vec3::new(-1.5, 0.92, 0.0)),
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

/// One step of the walk: `across` m/s along +X, falling at `FALL`.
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
        Vec3::new(across, -FALL, 0.0),
        step,
    );
}

/// The input: walking or not.
type Walking = bool;

fn across(walking: Walking) -> f32 {
    if walking {
        WALK
    } else {
        0.0
    }
}

#[test]
fn acceptance_6_a_predicted_player_walks_through_a_ragdoll_uncorrected() {
    let network = MemoryNetwork::new();
    let server_transport = link(1, &network);
    let address = server_transport.inner().address();
    let mut server = Headless::new(
        rig::app()
            .with_registry(registry())
            .with_replication(ReplicationConfig::default())
            .with_update(|tick: &mut Tick<'_>| {
                for event in tick.net.events().to_vec() {
                    if let NetEvent::Connected(peer) = event {
                        let player = player(tick.world);
                        tick.world.insert(player, SceneId::new());
                        tick.world.insert(player, Replicated::with_priority(4.0));
                        tick.world.insert(player, NetOwner(peer));
                    }
                }
            })
            .with_fixed_update(|tick: &mut Tick<'_>| {
                let players: Vec<(Entity, PeerId)> = tick
                    .world
                    .query::<NetOwner>()
                    .map(|(entity, owner)| (entity, owner.0))
                    .collect();
                let physics = tick.physics_3d;
                for (entity, peer) in players {
                    if let Some(walking) = tick.net.input::<Walking>(peer) {
                        walk(tick.world, physics, entity, across(walking), tick.delta);
                    }
                }
            }),
    );
    server
        .net_mut()
        .host_on(server_transport, NetConfig::default());

    let prediction = Rc::new(RefCell::new(Prediction::<Walking>::new()));
    let predicted = Rc::clone(&prediction);
    let walking = Rc::new(Cell::new(false));
    let walks = Rc::clone(&walking);
    let mut client_app = rig::app()
        .with_registry(registry())
        .with_replication(ReplicationConfig::default())
        .with_fixed_update(move |tick: &mut Tick<'_>| {
            let physics = tick.physics_3d;
            tick.predict(
                &mut predicted.borrow_mut(),
                walks.get(),
                |world, entity, walking, step| walk(world, physics, entity, across(*walking), step),
            );
        });
    // Standing on the player's line, on the default layers the player is
    // on too.
    let owner = rig::character(
        &mut client_app,
        Transform3D::from_translation(Vec3::new(0.5, 0.0, 0.0)),
        IDLE,
    );
    let mut client = Headless::new(client_app);
    client
        .net_mut()
        .join_on(link(2, &network), address, NetConfig::default());

    for _ in 0..60 {
        server.step(1, STEP);
        client.step(1, STEP);
    }
    let mine = prediction.borrow().entity().expect("predicting");
    // It falls as the player walks into it.
    rig::set_active(client.world_mut(), owner, true);
    walking.set(true);
    let before = prediction.borrow().stats().corrections;
    let (mut worst, mut closest) = (0.0f32, f32::MAX);
    for _ in 0..120 {
        server.step(1, STEP);
        client.step(1, STEP);
        let stats = prediction.borrow().stats();
        if stats.corrections > before {
            worst = worst.max(stats.last_error);
        }
        let world = client.world();
        let at = world.get::<Transform3D>(mine).expect("placed").translation;
        for (part, _) in rig::parts(world, owner) {
            let part_at = world.get::<Transform3D>(part).expect("placed").translation;
            closest = closest.min((part_at - at).with_y(0.0).length());
        }
    }
    let stats = prediction.borrow().stats();
    assert_eq!(rig::parts(client.world(), owner).len(), 11, "6a: it fell");
    assert!(stats.corrections > before, "6b: reconciled: {stats:?}");
    assert!(
        worst < 1e-4,
        "6c: a correction moved the player {worst} m: {stats:?}"
    );
    assert!(
        closest < 0.3,
        "6d: the player passed {closest} m from the nearest part, not through it"
    );
    let at = client
        .world()
        .get::<Transform3D>(mine)
        .expect("placed")
        .translation;
    assert!(at.x > 5.0, "6e: the player walked on to {at}");
}
