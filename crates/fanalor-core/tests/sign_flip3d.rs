//! A 3D rotation that only changed sign is not sent again (stage 156):
//! `q` and `−q` are one turn, and the wire form writes them alike, so
//! replication's byte compare sees no change.

use std::cell::Cell;
use std::rc::Rc;

use fanalor_core::net::{Conditioned, LinkConditions, MemoryNetwork, NetConfig};
use fanalor_core::replication::ReplicationConfig;
use fanalor_core::{App, Headless};
use fanalor_ecs::Entity;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{Replicated, SceneId, Transform3D};

const FRAME: f32 = 1.0 / 60.0;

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
