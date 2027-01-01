//! 3D lag compensation through `tick.net` (stage 156): over 40 ms of
//! latency each way, a client aims at a 3D body where it draws it, and the
//! server's rewound ray — at the client's view time — hits the body and the
//! piece on its child where they were, while a ray at the live world
//! misses. Bounded by `max_rewind`, and off with the history. What the
//! client was not sent — a compound's root out of its interest, and so
//! its pieces — no rewound query finds.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use fanalor_core::net::{Conditioned, LinkConditions, MemoryNetwork, NetConfig, NetEvent};
use fanalor_core::replication::{
    Interest, LagCompensation, NetOwner, Prediction, ReplicationConfig,
};
use fanalor_core::{App, Headless, QueryFilter, Rewound3D};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{
    hierarchy, Collider3D, LagCompensated, Replicated, RigidBody3D, SceneId, Transform3D,
};
use serde::{Deserialize, Serialize};

const FRAME: f32 = 1.0 / 60.0;
/// The body's half-width: a shot further off than this misses.
const HALF: f32 = 0.25;
/// Where the body's piece sits along +z from it.
const ARM: f32 = 1.0;
/// Where the far compounds sit along x, out of a small interest radius.
const FAR: f32 = 100.0;

/// What the client sends each step: where it sees the body, if it does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
struct Aim {
    x: Option<f32>,
}

/// One shot as the server tested it.
#[derive(Debug, Clone, Copy)]
struct Shot {
    /// The rewound rays found the body and its piece.
    rewound: bool,
    /// A ray at the live world found the body.
    live: bool,
    /// Ticks back from the newest held.
    back: f64,
    /// The rewound rays found the far body or its piece.
    far: bool,
    /// The rewound rays found the far crate or its piece: replicated, not
    /// lag-compensated.
    far_crate: bool,
}

/// A ray straight down through (x, ·, z), from above everything.
fn down(rewound: &Rewound3D<'_>, x: f32, z: f32) -> Option<Entity> {
    rewound
        .ray(Vec3::new(x, 10.0, z), Vec3::NEG_Y, 20.0, QueryFilter::new())
        .map(|hit| hit.entity)
}

/// A kinematic body `x` along x with a collider of its own and one on a
/// child `ARM` along +z — a compound, lag-compensated as a whole.
fn body(world: &mut World, x: f32) -> (Entity, Entity) {
    let body = world.spawn();
    world.insert(body, SceneId::new());
    world.insert(body, Transform3D::from_translation(Vec3::X * x));
    world.insert(body, Replicated::default());
    world.insert(body, RigidBody3D::new_kinematic());
    world.insert(body, Collider3D::cuboid(Vec3::splat(HALF)));
    world.insert(body, LagCompensated);
    let arm = arm_of(world, body, ARM);
    (body, arm)
}

/// A collider on a new child of `body`, `z` along z from it.
fn arm_of(world: &mut World, body: Entity, z: f32) -> Entity {
    let arm = world.spawn();
    world.insert(arm, SceneId::new());
    world.insert(arm, Transform3D::from_translation(Vec3::new(0.0, 0.0, z)));
    world.insert(arm, Collider3D::cuboid(Vec3::splat(HALF)));
    hierarchy::set_parent(world, arm, body).expect("a piece of the body");
    arm
}

fn link(latency: u64) -> LinkConditions {
    LinkConditions {
        latency: Duration::from_millis(latency),
        jitter: Duration::ZERO,
        loss: 0.0,
        duplicate: 0.0,
        bandwidth: 0,
    }
}

/// A server and a client: the server moves the body back and forth along x
/// (up to 8 m/s) and tests every shot the client sends; the client aims at
/// the body where it draws it. Answers the shots after the first two
/// seconds; `latency` is each way.
fn play(config: ReplicationConfig, latency: u64) -> Vec<Shot> {
    let network = MemoryNetwork::new();
    let server_transport = Conditioned::new(network.endpoint(), link(latency), 1);
    let address = server_transport.inner().address();

    let shots: Rc<RefCell<Vec<Shot>>> = Rc::default();
    type Compounds = [(Entity, Entity); 3];
    let spawned: Rc<RefCell<Option<Compounds>>> = Rc::default();
    let (recorded, bodies) = (shots.clone(), spawned.clone());
    let mut time = 0.0_f32;
    let mut late = None;
    let mut server = Headless::new(
        App::default()
            .with_replication(config.clone())
            .with_update(|tick| {
                for event in tick.net.events().to_vec() {
                    if let NetEvent::Connected(peer) = event {
                        let world = &mut *tick.world;
                        let player = world.spawn();
                        world.insert(player, SceneId::new());
                        world.insert(player, Transform3D::default());
                        world.insert(player, Replicated::default());
                        world.insert(player, NetOwner(peer));
                    }
                }
            })
            .with_fixed_update(move |tick| {
                let [(body, arm), far, far_crate] = *bodies.borrow_mut().get_or_insert_with(|| {
                    let far_crate = body(tick.world, -FAR);
                    tick.world.remove::<LagCompensated>(far_crate.0);
                    [body(tick.world, 0.0), body(tick.world, FAR), far_crate]
                });
                // A piece the far crate gets half way, after many a shot.
                if time > 4.0 && late.is_none() {
                    let piece = arm_of(tick.world, far_crate.0, -ARM);
                    late = Some(piece);
                }
                let peers: Vec<_> = tick
                    .world
                    .query::<NetOwner>()
                    .map(|(_, owner)| owner.0)
                    .collect();
                for peer in peers {
                    let Some(Aim { x: Some(x) }) = tick.net.input::<Aim>(peer) else {
                        continue;
                    };
                    let newest = tick
                        .net
                        .pose_history_3d()
                        .and_then(|h| h.newest())
                        .map_or(0.0, f64::from);
                    let rewound = tick.net.rewound_3d(tick.world, tick.physics_3d, peer);
                    let live = Rewound3D::live(tick.world, tick.physics_3d);
                    recorded.borrow_mut().push(Shot {
                        rewound: down(&rewound, x, 0.0) == Some(body)
                            && down(&rewound, x, ARM) == Some(arm),
                        live: down(&live, x, 0.0) == Some(body),
                        back: tick.net.rewind_target(peer).map_or(0.0, |t| newest - t),
                        far: down(&rewound, FAR, 0.0) == Some(far.0)
                            || down(&rewound, FAR, ARM) == Some(far.1),
                        far_crate: down(&rewound, -FAR, 0.0) == Some(far_crate.0)
                            || down(&rewound, -FAR, ARM) == Some(far_crate.1)
                            || late.is_some_and(|late| down(&rewound, -FAR, -ARM) == Some(late)),
                    });
                }
                time += tick.delta;
                if let Some(t) = tick.world.get_mut::<Transform3D>(body) {
                    t.translation.x = 4.0 * (time * 2.0).sin();
                }
            }),
    );
    server
        .net_mut()
        .host_on(server_transport, NetConfig::default());

    let prediction = Rc::new(RefCell::new(Prediction::<Aim>::new()));
    let predicted = prediction.clone();
    let mut client = Headless::new(App::default().with_replication(config).with_fixed_update(
        move |tick| {
            let mine = predicted.borrow().entity();
            // The body nearest the middle, where the client draws it.
            let x = tick
                .world
                .query::<Replicated>()
                .filter(|(entity, _)| Some(*entity) != mine)
                .filter_map(|(entity, _)| tick.world.get::<Transform3D>(entity))
                .map(|t| t.translation.x)
                .find(|x| x.abs() < FAR / 2.0);
            tick.predict(&mut predicted.borrow_mut(), Aim { x }, |_, _, _, _| {});
        },
    ));
    client.net_mut().join_on(
        Conditioned::new(network.endpoint(), link(latency), 2),
        address,
        NetConfig::default(),
    );

    for _ in 0..360 {
        server.step(1, FRAME);
        client.step(1, FRAME);
    }
    assert!(prediction.borrow().entity().is_some(), "the client joined");
    let all = shots.borrow().clone();
    all.into_iter().skip(120).collect()
}

#[test]
fn a_rewound_ray_hits_a_3d_body_where_the_client_saw_it_and_not_where_it_is() {
    let shots = play(ReplicationConfig::default(), 40);
    assert!(shots.len() > 150, "{} shots", shots.len());
    // Rewound by the round trip and the jitter buffer, as in 2D.
    let back: f64 = shots.iter().map(|s| s.back).sum::<f64>() / shots.len() as f64;
    assert!((5.0..12.0).contains(&back), "rewound {back:.2} ticks");
    let rewound = shots.iter().filter(|s| s.rewound).count();
    let live = shots.iter().filter(|s| s.live).count();
    assert_eq!(
        rewound,
        shots.len(),
        "every shot hits the body and its piece where it was aimed"
    );
    assert!(
        live * 2 < shots.len(),
        "most would miss the live world: {live} of {}",
        shots.len()
    );
    // Without interest management the far compounds were sent, and are
    // there.
    assert!(shots.iter().all(|s| s.far && s.far_crate));
}

#[test]
fn what_the_client_was_not_sent_it_cannot_hit_nor_its_pieces() {
    let shots = play(
        ReplicationConfig::default().with_interest(Some(Interest::new(10.0))),
        40,
    );
    assert!(shots.len() > 150, "{} shots", shots.len());
    assert!(
        shots.iter().all(|s| !s.far),
        "the far body and its piece are hidden"
    );
    assert!(
        shots.iter().all(|s| !s.far_crate),
        "and so is a far compound that is not lag-compensated"
    );
    assert!(shots.iter().all(|s| s.rewound), "the near one is not");
}

#[test]
fn a_3d_rewind_stops_at_max_rewind() {
    let shots = play(
        ReplicationConfig::default().with_lag_compensation(Some(
            LagCompensation::default().with_max_rewind(Duration::from_millis(50)),
        )),
        40,
    );
    // Three ticks back at most, where the client looked further.
    assert!(shots.iter().all(|s| s.back <= 3.0 + 1e-5), "{shots:?}");
    assert!(shots.iter().any(|s| s.back > 2.9));
    let rewound = shots.iter().filter(|s| s.rewound).count();
    assert!(
        rewound * 2 < shots.len(),
        "the bound costs the laggy shooter: {rewound} of {} hit",
        shots.len()
    );
}

#[test]
fn without_a_history_every_3d_query_is_live() {
    let shots = play(ReplicationConfig::default().with_lag_compensation(None), 40);
    assert!(shots.len() > 150);
    assert!(shots.iter().all(|s| s.rewound == s.live && s.back == 0.0));
}
