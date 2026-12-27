//! The whole command line on a transport of the game's own (issue #269).
//!
//! Run by `cargo test`, this starts itself as a game's server binary —
//! `cli::main`, its flags on a real command line — whose `make` wraps the
//! ports the flags name. Every flag must do what it does without a wrapper;
//! a client that wraps alike plays through a relay that sees only sealed
//! datagrams, one that does not hears nothing, and the server's goodbye
//! arrives sealed too.

use std::net::UdpSocket;
use std::path::Path;
use std::process::{Child, Command, ExitCode};
use std::time::{Duration, Instant};

use fanalor_core::net::{
    self, ChannelId, DisconnectReason, LobbyConfig, NetConfig, NetEvent, PeerId, SearchOptions,
    SessionRole, UdpTransport,
};
use fanalor_core::replication::ReplicationConfig;
use fanalor_core::{App, Headless, Tick};
use fanalor_scene::{Replicated, SceneId, Transform2D};
use fanalor_testkit::Scratch;

#[path = "../../fanalor-net/tests/support/relay.rs"]
mod relay;
#[path = "../../fanalor-net/tests/support/sealing.rs"]
mod sealing;

use relay::Relay;
use sealing::Log;

const AS_SERVER: &str = "FANALOR_TEST_SEALED_SERVER";
const ENTITIES: usize = 300;
const NAME: &str = "the_command_line_runs_on_the_game_s_transport";

fn main() -> ExitCode {
    if std::env::var_os(AS_SERVER).is_some() {
        return serve();
    }
    // `cargo test`'s harness is off, its arguments are not.
    match asked(std::env::args().skip(1)) {
        Asked::List => println!("{NAME}: test"),
        Asked::Nothing => {}
        Asked::Run => {
            play();
            println!("test {NAME} ... ok");
        }
    }
    ExitCode::SUCCESS
}

/// What a test runner's arguments ask of this binary's one test.
#[derive(PartialEq)]
enum Asked {
    Run,
    List,
    Nothing,
}

/// Reads them as the standard harness does, as far as one test needs:
/// `--list`, `--ignored`, `--exact`, `--skip` and names to filter by.
fn asked(args: impl Iterator<Item = String>) -> Asked {
    let (mut list, mut ignored, mut exact) = (false, false, false);
    let (mut names, mut skipped) = (Vec::new(), Vec::new());
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--list" => list = true,
            "--ignored" => ignored = true,
            "--exact" => exact = true,
            "--skip" => skipped.extend(args.next()),
            // The rest that take a value, which is no name.
            "--format" | "--color" | "--test-threads" | "--logfile" | "--shuffle-seed" | "-Z" => {
                args.next();
            }
            flag if flag.starts_with('-') => {
                skipped.extend(flag.strip_prefix("--skip=").map(str::to_owned))
            }
            _ => names.push(arg),
        }
    }
    let is = |wanted: &String| {
        if exact {
            NAME == wanted
        } else {
            NAME.contains(wanted.as_str())
        }
    };
    if ignored || skipped.iter().any(is) || !(names.is_empty() || names.iter().any(is)) {
        Asked::Nothing
    } else if list {
        Asked::List
    } else {
        Asked::Run
    }
}

fn app() -> App {
    App::default().with_replication(ReplicationConfig::default().with_bytes_per_snapshot(6_000))
}

/// The game's server binary, whose `main` is `cli::main` and no more.
fn serve() -> ExitCode {
    let log = Log::default();
    let wrapper = log.wrapper();
    let mut spawned = false;
    let ran = fanalor_server::cli::main("sealed-server", |args| {
        let config = args.options.host.config.clone();
        args.options.host.config = config.with_wrapper(wrapper);
        app().with_update(move |tick: &mut Tick<'_>| {
            if !std::mem::replace(&mut spawned, true) {
                for _ in 0..ENTITIES {
                    let entity = tick.world.spawn();
                    tick.world.insert(entity, SceneId::new());
                    tick.world.insert(entity, Transform2D::default());
                    tick.world.insert(entity, Replicated::default());
                }
            }
            if !tick.net.take_received().is_empty() {
                tick.quit();
            }
        })
    });
    let seen = log.seen();
    assert_eq!(seen.roles, [SessionRole::Server]);
    // The clear client's request was dropped, and nothing else.
    assert!(seen.too_large == 0 && seen.refused == 1, "{seen:?}");
    ran
}

/// Killed however the test ends.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The `kind` port in the file `--port-file` names, once it is whole.
fn port(file: &Path, kind: &str) -> u16 {
    let start = Instant::now();
    loop {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        // The probe port's line is its last.
        if text.contains("discovery ") && text.ends_with('\n') {
            return text
                .lines()
                .find_map(|line| line.strip_prefix(kind)?.trim().parse().ok())
                .unwrap_or_else(|| panic!("a {kind} port in {text:?}"));
        }
        assert!(start.elapsed() < Duration::from_secs(30), "no port file");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn play() {
    let dir = Scratch::new("fanalor-sealed-server");
    let ports = dir.join("ports");
    let mut server = Running(
        Command::new(std::env::current_exe().expect("this test"))
            .env(AS_SERVER, "1")
            .args(["--bind", "127.0.0.1", "--udp", "0", "--ws", "0"])
            .args(["--discovery", "0", "--name", "Sealed", "--protocol", "269"])
            .args(["--tick", "30", "--max-players", "3", "--seconds", "60"])
            .arg("--port-file")
            .arg(&ports)
            .spawn()
            .expect("the server starts"),
    );
    let udp = port(&ports, "udp ");
    assert_ne!(port(&ports, "ws "), udp);
    let probes = port(&ports, "discovery ");

    // A client that speaks in the clear, as one of 0.6.2 would, asks once.
    let plain = UdpSocket::bind("127.0.0.1:0").expect("binds");
    let mut request = vec![1];
    request.extend(net::PROTOCOL_VERSION.to_le_bytes());
    request.resize(64, 0);
    plain.send_to(&request, ("127.0.0.1", udp)).expect("sends");

    let log = Log::default();
    let config = NetConfig::default()
        .with_protocol(269)
        .with_wrapper(log.wrapper());
    let bind = || UdpTransport::bind("127.0.0.1:0").expect("binds");
    let at = net::parse(&format!("udp://127.0.0.1:{udp}")).expect("parses");
    let mut relay = Relay::new(bind(), bind(), at);
    let door = relay.door().local_socket();
    let mut client = Headless::new(app().with_lobby(LobbyConfig::default().with_name("Ada")));
    let fingerprint = client.net().session_fingerprint(config.clone());
    let search = SearchOptions::default()
        .with_broadcast(false)
        .with_targets(vec![([127, 0, 0, 1], probes).into()])
        .with_timeout(Duration::from_secs(20))
        .with_fingerprint(fingerprint);
    client.net_mut().discover(search).expect("a socket");
    client
        .net_mut()
        .join(&format!("udp://{door}"), config)
        .expect("dials");

    let mut events = Vec::new();
    let mut step = |client: &mut Headless| {
        relay.pump();
        client.step(1, 0.005);
        relay.pump();
        events.extend(client.net().events().iter().copied());
        std::thread::sleep(Duration::from_millis(5));
    };
    let start = Instant::now();
    let arrived = |client: &Headless| client.world().query::<Replicated>().count();
    while arrived(&client) < ENTITIES || client.net().discovered().is_empty() {
        let count = arrived(&client);
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "{count} of {ENTITIES} arrived; {:?}",
            log.seen()
        );
        step(&mut client);
    }
    let found = client.net().discovered()[0].clone();
    assert_eq!((found.name.as_str(), found.max_players), ("Sealed", 3));
    assert!(found.compatible, "--protocol and the lobby: {found:?}");
    assert_eq!(found.udp, Some(format!("udp://127.0.0.1:{udp}")));
    let lobby = client.net().lobby().expect("a lobby").lobby();
    assert_eq!(lobby.max_players(), 3, "--max-players");

    // Its game quits at any message, and its goodbye comes sealed.
    client
        .net_mut()
        .send(PeerId::SERVER, ChannelId::RELIABLE_ORDERED, b"enough")
        .expect("queues");
    while client.net().endpoint().is_some_and(|e| e.peer_count() > 0) {
        assert!(start.elapsed() < Duration::from_secs(40), "no goodbye");
        step(&mut client);
    }
    assert_eq!(
        events,
        [
            NetEvent::Connected(PeerId::SERVER),
            NetEvent::Disconnected {
                peer: PeerId::SERVER,
                reason: DisconnectReason::Shutdown
            }
        ]
    );
    assert!(server.0.wait().expect("ends").success());

    assert!(!relay.passed.is_empty());
    assert!(relay.passed.iter().all(|p| p.sealed && p.len <= 1200));
    assert!(relay.passed.iter().any(|p| p.len > 1050), "whole fragments");
    let seen = log.seen();
    assert_eq!((seen.too_large, seen.refused), (0, 0), "{seen:?}");
    plain.set_nonblocking(true).expect("sets");
    assert!(plain.recv_from(&mut [0; 2000]).is_err(), "no answer");
}
