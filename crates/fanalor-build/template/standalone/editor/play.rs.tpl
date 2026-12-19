//! The editor opens the game, plays it and stops, as a person would: the
//! game and the editor built together, the editor started on
//! `game/build.ron` with its bridge, the game's library loaded (its stamp
//! accepted), Play, `{{walk}}` held, the player walked by the game's own
//! code, Stop, and the scene back where it was. And a game built with the
//! whole workspace — whose tools turn on engine features the editor is
//! built without — is rebuilt by the editor with itself, and loaded.
//!
//! Launches the editor, so it needs a display and a GPU adapter; ignored
//! by default. Under Xvfb with a software Vulkan driver (Mesa's lavapipe),
//! one at a time (each builds what it needs):
//!
//!   xvfb-run -a cargo test -p {{package}}-editor --test play -- --ignored --test-threads=1

use std::path::{Path, PathBuf};
use std::process::{Child, Command as Process, Stdio};
use std::time::{Duration, Instant};

use fanalor_bridge::{BridgeClient, Command};
use fanalor_scene::{{transform}};
use serde_json::Value;

const WAIT: Duration = Duration::from_secs(120);

/// How long the editor may take to rebuild the game with itself: the game
/// crate compiled again against the editor's build of the engine.
const REBUILD: Duration = Duration::from_secs(900);

/// The workspace's root: this crate is `editor/`, beside `game/`.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the editor crate is in the workspace")
        .to_path_buf()
}

/// The editor process, killed when the test ends however it ends.
struct Editor {
    child: Child,
    log: PathBuf,
}

impl Editor {
    fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_else(|e| format!("(no log: {e})"))
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `cargo build <args>` in the workspace, in this test's profile.
fn cargo_build(args: &[&str]) {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut build = Process::new(cargo);
    build.current_dir(root()).arg("build").args(args);
    if !cfg!(debug_assertions) {
        build.arg("--release");
    }
    let status = build.status().expect("cargo runs");
    assert!(status.success(), "cargo build {args:?}: {status}");
}

/// `cargo build -p {{package}}-editor -p {{package}}`: the game's library
/// beside the editor's executable, built with it, as the editor's stamp
/// asks.
fn build_together() {
    cargo_build(&["--package", "{{package}}-editor", "--package", "{{package}}"]);
}

/// `cargo build --workspace`, then the editor alone: the game's library
/// is the workspace's build — the tools' engine features on — and the
/// editor's executable is not.
fn build_apart() {
    cargo_build(&["--workspace"]);
    cargo_build(&["--package", "{{package}}-editor"]);
}

/// Starts the editor on the game's first scene and waits for its bridge.
fn launch() -> (Editor, BridgeClient) {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .expect("a free port");
    let log = std::env::temp_dir().join(format!("{{package}}-editor-{port}.log"));
    let stderr = std::fs::File::create(&log).expect("the log file");
    let manifest = root().join("game").join("build.ron");
    let child = Process::new(env!("CARGO_BIN_EXE_{{package}}-editor"))
        .arg("--game")
        .arg(&manifest)
        .args(["scenes/main.ron", "--bridge", &port.to_string()])
        .env("RUST_LOG", "info")
        .stdout(Stdio::null())
        .stderr(stderr)
        .spawn()
        .expect("the editor starts");
    let mut editor = Editor { child, log };
    let start = Instant::now();
    loop {
        if let Ok(client) = BridgeClient::connect(port, Duration::from_secs(2)) {
            return (editor, client);
        }
        if let Ok(Some(status)) = editor.child.try_wait() {
            panic!("the editor exited ({status}):\n{}", editor.log());
        }
        assert!(
            start.elapsed() < WAIT,
            "the bridge never answered:\n{}",
            editor.log()
        );
        std::thread::sleep(Duration::from_millis(300));
    }
}

fn call(client: &mut BridgeClient, editor: &Editor, command: Command) -> Value {
    client
        .call(command, WAIT)
        .unwrap_or_else(|e| panic!("the bridge refused: {e}\n{}", editor.log()))
}

/// Asks `status` until `ready` says yes, or fails with the editor's log.
fn wait_until(
    client: &mut BridgeClient,
    editor: &Editor,
    what: &str,
    ready: impl Fn(&Value) -> bool,
) -> Value {
    wait_within(client, editor, what, WAIT, ready)
}

/// [`wait_until`], giving it `within`.
fn wait_within(
    client: &mut BridgeClient,
    editor: &Editor,
    what: &str,
    within: Duration,
    ready: impl Fn(&Value) -> bool,
) -> Value {
    let start = Instant::now();
    loop {
        let status = call(client, editor, Command::Status);
        if ready(&status) {
            return status;
        }
        assert!(
            start.elapsed() < within,
            "{what}, never: {status}\n{}",
            editor.log()
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Where the player stands along the ground: its translation without the
/// height (y), read from the live world.
fn player_on_ground(client: &mut BridgeClient, editor: &Editor) -> Option<Vec<f32>> {
    let read = call(client, editor, Command::Read);
    let transform = read["entities"]
        .as_array()?
        .iter()
        .find(|entity| entity["name"] == "Player")?["components"][{{transform}}::NAME]
        .as_str()?
        .to_owned();
    let start = transform.find("translation:(")? + "translation:(".len();
    let numbers: Vec<f32> = transform[start..]
        .split(')')
        .next()?
        .split(',')
        .map(|n| n.trim().parse().ok())
        .collect::<Option<_>>()?;
    Some(
        numbers
            .iter()
            .enumerate()
            .filter(|(axis, _)| *axis != 1)
            .map(|(_, n)| *n)
            .collect(),
    )
}

fn distance(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b) * (a - b))
        .sum::<f32>()
        .sqrt()
}

#[test]
#[ignore = "launches the editor: needs a display and a GPU adapter"]
fn the_editor_plays_the_game_and_stops() {
    build_together();
    let (editor, mut client) = launch();

    let status = wait_until(&mut client, &editor, "the game loaded", |status| {
        !status["game"]["loaded"].is_null() || !status["game"]["problem"].is_null()
    });
    assert!(
        status["game"]["problem"].is_null(),
        "the editor refused the game: {status}\n{}",
        editor.log()
    );
    let start = Instant::now();
    let at_rest = loop {
        if let Some(at) = player_on_ground(&mut client, &editor) {
            break at;
        }
        assert!(start.elapsed() < WAIT, "the scene never opened");
        std::thread::sleep(Duration::from_millis(200));
    };

    call(&mut client, &editor, Command::Play);
    wait_until(&mut client, &editor, "playing", |status| {
        status["play"] == "Playing"
    });
    call(
        &mut client,
        &editor,
        Command::Input {
            action: "{{walk}}".to_owned(),
            frames: 120,
        },
    );
    // Walked by the game's code: without its library nothing moves the
    // player along the ground.
    let start = Instant::now();
    loop {
        let at = player_on_ground(&mut client, &editor).expect("the player is there");
        let walked = distance(&at, &at_rest);
        if walked > 0.5 {
            break;
        }
        assert!(
            start.elapsed() < WAIT,
            "{{walk}} walked the player {walked}, not 0.5\n{}",
            editor.log()
        );
        std::thread::sleep(Duration::from_millis(100));
    }

    call(&mut client, &editor, Command::Stop);
    wait_until(&mut client, &editor, "editing again", |status| {
        status["play"] == "Editing"
    });
    let back = player_on_ground(&mut client, &editor).expect("the player is there");
    assert!(
        distance(&back, &at_rest) < 1e-4,
        "Stop puts the scene back: {back:?}, not {at_rest:?}"
    );
}

#[test]
#[ignore = "launches the editor: needs a display and a GPU adapter"]
fn the_editor_rebuilds_a_game_the_tools_built() {
    build_apart();
    let (editor, mut client) = launch();
    // Its stamp refuses the workspace's library; the editor builds the game
    // with itself, once, and loads that.
    let status = wait_within(
        &mut client,
        &editor,
        "the game rebuilt and loaded",
        REBUILD,
        |status| {
            let game = &status["game"];
            !game["loaded"].is_null() || (!game["problem"].is_null() && game["building"] == false)
        },
    );
    assert!(
        !status["game"]["loaded"].is_null() && status["game"]["problem"].is_null(),
        "the editor did not load the game it rebuilt: {status}\n{}",
        editor.log()
    );
    assert!(
        editor.log().contains("building the game with this editor"),
        "the workspace's library was loaded as it was, not rebuilt:\n{}",
        editor.log()
    );
}
