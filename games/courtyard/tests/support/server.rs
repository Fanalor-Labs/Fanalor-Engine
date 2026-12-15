//! The courtyard's dedicated server as its own process, and a headless
//! bot joining it: what the tests that play against `courtyard-server`
//! share.
//!
//! Each test file includes it with `#[path = "support/server.rs"]`.
// Shared by several test binaries, each of which uses only part of it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use courtyard::{replication_config, Courtyard, Pilot, Session, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, WindowConfig};
use fanalor_testkit::Scratch;

/// The server process, killed however the test ends.
pub struct Server {
    child: Child,
    log: PathBuf,
    /// Its port file's and its log's folder, removed with it.
    _dir: Scratch,
}

impl Server {
    pub fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

/// The server, its UDP port and the port it answers LAN probes on.
pub fn start_server() -> (Server, u16, u16) {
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
pub fn client(port: u16) -> Headless {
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
