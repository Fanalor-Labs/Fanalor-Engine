//! The courtyard's dedicated server as its own process, and two headless
//! clients — bots — joining it over UDP: found on the LAN first, then
//! readying up in its lobby, the first in (the lobby's host) starting the
//! match, each predicting its own player while the server decides the
//! gems. Both clients must see the gems the server left, and the server
//! must have simulated each one's inputs. One client's sends wait 60 ms.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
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
use fanalor_testkit::Scratch;

/// The server process, killed however the test ends.
struct Server {
    child: Child,
    log: PathBuf,
    /// Its port file's and its log's folder, removed with it.
    _dir: Scratch,
}

impl Server {
    fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

/// The server, its UDP port and the port it answers LAN probes on.
fn start_server() -> (Server, u16, u16) {
    let dir = Scratch::new("courtyard-server");
    let ports = dir.path().join("ports");
    let log = dir.path().join("server.log");
    let child = Command::new(env!("CARGO_BIN_EXE_courtyard-server"))
        .arg("--asset-root")
        .arg(assets())
        .args([
            "--udp",
            "0",
            "--ws",
            "off",
            "--seconds",
            "90",
            "--discovery",
            "0",
            "--port-file",
        ])
        .arg(&ports)
        .env("RUST_LOG", "info")
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&log).expect("the log"))
        .spawn()
        .expect("the server starts");
    let server = Server {
        child,
        log,
        _dir: dir,
    };
    let start = Instant::now();
    loop {
        if let Ok(text) = std::fs::read_to_string(&ports) {
            let port = |kind: &str| {
                text.lines()
                    .find_map(|line| line.strip_prefix(kind))
                    .and_then(|p| p.trim().parse().ok())
            };
            if let (Some(udp), Some(probes)) = (port("udp "), port("discovery ")) {
                return (server, udp, probes);
            }
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "the server never wrote its port:\n{}",
            server.log()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A bot that joins as the game would: `Session::Join`, its lobby turned
/// on by the game.
fn client(port: u16) -> Headless {
    let app = App::new(WindowConfig::default())
        .with_asset_root(assets())
        .with_replication(replication_config())
        .with_game(Courtyard::new(
            Session::Join(format!("udp://127.0.0.1:{port}")),
            Pilot::Bot,
        ));
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    Headless::open(app, &scene).expect("the scene loads")
}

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
