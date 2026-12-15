//! The courtyard's dedicated server as its own process, and two headless
//! clients — bots — joining it over UDP: found on the LAN first, then
//! readying up in its lobby, the first in (the lobby's host) starting the
//! match, each predicting its own player while the server decides the
//! gems. Both clients must see the gems the server left, and the server
//! must have simulated each one's inputs. One client's sends wait 60 ms.

use std::time::{Duration, Instant};

use courtyard::{
    lobby_config, net_config, replication_config, Courtyard, Gem, Pilot, Session, FIRST_SCENE,
    GAME_ID,
};
use fanalor_assets::AssetPath;
use fanalor_core::net::{
    Address, Conditioned, LanSearch, LinkConditions, LobbyPhase, SearchOptions, UdpTransport,
};
use fanalor_core::{App, Headless, Net, WindowConfig};

#[path = "support/server.rs"]
mod server;

use server::{assets, client, start_server};

/// A bot whose sends wait `latency`, joined before the game's first turn,
/// so the game leaves the session be — its lobby turned on by hand, as
/// the game would have.
fn slow_client(port: u16, latency: Duration) -> Headless {
    let app = App::new(WindowConfig::default())
        .with_asset_root(assets())
        .with_replication(replication_config())
        .with_lobby(lobby_config())
        .with_game(Courtyard::new(Session::Solo, Pilot::Bot));
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    let mut game = Headless::open(app, &scene).expect("the scene loads");
    let socket = UdpTransport::bind("127.0.0.1:0").expect("a socket");
    let link = LinkConditions {
        latency,
        ..LinkConditions::default()
    };
    let server = Address::Udp(([127, 0, 0, 1], port).into());
    game.net_mut()
        .join_on(Conditioned::new(socket, link, 7), server, net_config());
    game
}

fn gems_left(game: &Headless) -> usize {
    game.world().query::<Gem>().count()
}

#[test]
fn a_server_and_two_bots_play_the_courtyard_over_udp() {
    let (server, port, probes) = start_server();
    let mut clients = [slow_client(port, Duration::from_millis(60)), client(port)];

    // Found on the LAN — probed over loopback, which every container
    // passes — as a courtyard a client of this build can join.
    let mut search = LanSearch::start(
        SearchOptions::default()
            .with_broadcast(false)
            .with_targets(vec![([127, 0, 0, 1], probes).into()])
            .with_timeout(Duration::from_secs(10))
            .with_game(GAME_ID)
            .with_fingerprint(clients[0].net().session_fingerprint(net_config())),
    )
    .expect("a socket");
    let start = Instant::now();
    while search.servers().is_empty() && !search.is_finished() {
        search.poll(start.elapsed());
        std::thread::sleep(Duration::from_millis(10));
    }
    let found = search.servers().first().expect("the server answered");
    assert_eq!(found.name, "Courtyard server");
    assert!(found.compatible, "{found:?}");
    assert_eq!((found.players, found.max_players), (0, 4));
    assert_eq!(found.udp, Some(format!("udp://127.0.0.1:{port}")));

    // Stepped with the wall clock: the server keeps real time. Until a gem
    // is taken and both clients see it gone.
    let start = Instant::now();
    let mut last = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(8));
        let delta = last.elapsed().as_secs_f32();
        last = Instant::now();
        for client in &mut clients {
            client.step(1, delta);
        }
        let left = clients.each_ref().map(gems_left);
        if left[0] < 4 && left[0] == left[1] {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "no gem taken in a minute: {left:?}\nserver:\n{}",
            server.log()
        );
    }

    // The lobby ran first: both in, one host, the match started.
    for client in &clients {
        let lobby = client.net().lobby().expect("a lobby");
        assert_eq!(lobby.lobby().phase(), LobbyPhase::Playing);
        assert_eq!(lobby.lobby().len(), 2, "{:?}", lobby.lobby());
    }
    assert_eq!(
        clients
            .iter()
            .filter(|c| c.net().lobby().is_some_and(|l| l.is_host()))
            .count(),
        1,
        "one host"
    );
    let log = server.log();
    assert!(log.contains("the match starts with 2 players"), "{log}");
    assert!(log.contains("gem taken"), "the server took it:\n{log}");
    // Each client has its own player, predicted, and the server simulated
    // what it sent.
    for client in &clients {
        let me = client.net().local_id().expect("joined");
        assert!(Net::owned_by(client.world(), me).is_some());
        let acked = client
            .net()
            .replication()
            .and_then(|r| r.client())
            .map(|c| c.input_ack());
        assert!(acked > Some(30), "inputs simulated: {acked:?}");
    }
    eprintln!("server:\n{log}");
}
