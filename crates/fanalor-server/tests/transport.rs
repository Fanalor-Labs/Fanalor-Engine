//! A dedicated server on a transport of the game's own (issue #269): around
//! the sockets the engine opens, and one made by the game. On both, the
//! lobby, the tick rate, the LAN probes and replication are what they are on
//! the engine's own, and a client that wraps its transport alike plays.

use std::time::{Duration, Instant};

use fanalor_core::net::{
    self, Address, Advertise, HostOptions, LobbyConfig, MemoryNetwork, NetConfig, SearchOptions,
    SessionError, SessionRole, Transport, WrapContext,
};
use fanalor_core::replication::ReplicationConfig;
use fanalor_core::{App, Headless};
use fanalor_scene::{Replicated, SceneId, Transform2D};
use fanalor_server::{Server, ServerError, ServerOptions};

#[path = "../../fanalor-net/tests/support/sealing.rs"]
mod sealing;

use sealing::Log;

const ENTITIES: usize = 300;

/// Snapshots of several datagrams each.
fn app() -> App {
    App::default().with_replication(ReplicationConfig::default().with_bytes_per_snapshot(6_000))
}

fn options(config: NetConfig) -> ServerOptions {
    let mut options = ServerOptions::default();
    options.host = HostOptions::default()
        .with_bind([127, 0, 0, 1].into())
        .with_udp_port(Some(0))
        .with_websocket_port(Some(0))
        .with_config(config)
        .with_discovery(Some(
            Advertise::default().with_port(0).with_name("Sealed room"),
        ));
    options.tick_rate = 50;
    options.lobby = Some(LobbyConfig::default().with_max_players(3));
    options
}

fn sealed(log: &Log) -> NetConfig {
    NetConfig::default().with_wrapper(log.wrapper())
}

/// Plays `server`, reached at `at`, with the client `join` starts until its
/// world is there.
fn play(mut server: Server, log: &Log, at: Address, join: impl FnOnce(&mut Headless)) {
    assert_eq!(server.step(), Duration::from_millis(20), "its tick rate");
    for _ in 0..ENTITIES {
        let world = server.headless_mut().world_mut();
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        world.insert(entity, Transform2D::default());
        world.insert(entity, Replicated::default());
    }
    let mut client = Headless::new(app().with_lobby(LobbyConfig::default().with_name("Ada")));
    client.net_mut().discover(probe(&server)).expect("a socket");
    join(&mut client);

    let start = Instant::now();
    let arrived = |client: &Headless| client.world().query::<Replicated>().count();
    while arrived(&client) < ENTITIES || client.net().discovered().is_empty() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "{} of {ENTITIES} arrived, {:?} found; {:?}",
            arrived(&client),
            client.net().discovered(),
            log.seen()
        );
        server.tick();
        client.step(1, 0.02);
        std::thread::sleep(Duration::from_millis(1));
    }

    let lobby = client.net().lobby().expect("the session has a lobby");
    assert_eq!(lobby.lobby().max_players(), 3, "the server's");
    assert_eq!(lobby.lobby().entries().len(), 1);
    let found = &client.net().discovered()[0];
    assert_eq!(
        (found.name.as_str(), found.max_players),
        ("Sealed room", 3),
        "{found:?}"
    );
    let seen = log.seen();
    assert_eq!((seen.too_large, seen.refused), (0, 0), "{seen:?}");
    assert!(seen.longest > 1050, "whole fragments went: {seen:?}");
    let client = SessionRole::Client { server: at };
    assert_eq!(seen.roles, [SessionRole::Server, client]);
}

fn probe(server: &Server) -> SearchOptions {
    SearchOptions::default()
        .with_broadcast(false)
        .with_targets(vec![server.discovery_addr().expect("answers probes")])
        .with_timeout(Duration::from_secs(20))
}

#[test]
fn a_server_s_sockets_go_inside_the_game_s_transport() {
    let log = Log::default();
    let server = Server::new(app(), &options(sealed(&log))).expect("hosts");
    let addresses = server.addresses();
    let [Address::Udp(at), Address::WebSocket(_)] = addresses[..] else {
        panic!("both ports, through the wrapper: {addresses:?}");
    };
    play(server, &log, Address::Udp(at), |client| {
        client
            .net_mut()
            .join(&format!("udp://{at}"), sealed(&log))
            .expect("dials");
    });
}

#[test]
fn a_server_hosts_on_a_transport_already_made() {
    let network = MemoryNetwork::new();
    let log = Log::default();
    let seal = log.wrapper();
    let transport = network.endpoint();
    let address = transport.address();
    // Wrapped by hand, as a game does that makes its transport itself.
    let server = Server::new_on(
        app(),
        seal(Box::new(transport), &WrapContext::server()),
        &options(NetConfig::default()),
    )
    .expect("hosts");
    assert_eq!(server.addresses(), [address], "no port was opened");
    play(server, &log, address, |client| {
        let transport = seal(Box::new(network.endpoint()), &WrapContext::client(address));
        client
            .net_mut()
            .join_on(transport, address, NetConfig::default());
    });
}

#[test]
fn a_scene_opens_on_a_transport_already_made() {
    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
    let scene = fanalor_assets::AssetPath::new("scenes/sandbox.ron").expect("a path");
    let transport = MemoryNetwork::new().endpoint();
    let address = transport.address();
    let server = Server::open_on(
        App::default().with_asset_root(assets),
        &scene,
        transport,
        &options(NetConfig::default()),
    )
    .expect("hosts");
    assert_eq!(server.addresses(), [address]);
    assert!(server.headless().world().query::<SceneId>().count() > 0);
}

#[test]
fn a_transport_too_small_for_a_session_does_not_start_a_server() {
    struct Tiny;
    impl Transport for Tiny {
        fn send(&mut self, _: Address, _: &[u8]) -> Result<(), net::TransportError> {
            Ok(())
        }
        fn recv(&mut self) -> Result<Option<net::Datagram>, net::TransportError> {
            Ok(None)
        }
        fn reaches(&self, _: Address) -> bool {
            true
        }
        fn local_addr(&self) -> Option<Address> {
            None
        }
        fn max_payload(&self) -> usize {
            500
        }
    }
    let config = NetConfig::default().with_wrapper(|_, _| Box::new(Tiny));
    let results = [
        Server::new(app(), &options(config)).map(drop),
        Server::new_on(app(), Tiny, &options(NetConfig::default())).map(drop),
    ];
    for result in results {
        assert!(matches!(
            result,
            Err(ServerError::Session(SessionError::PayloadTooSmall(500)))
        ));
    }
}
