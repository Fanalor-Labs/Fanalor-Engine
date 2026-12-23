//! What every test that launches the editor shares: a scratch project, the
//! editor process on it, and its bridge.

// Shared by several test binaries, each of which uses only part of it.
#![allow(dead_code)]

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command as Process, Stdio};
use std::time::{Duration, Instant};

use fanalor_bridge::{BridgeClient, Command};
use fanalor_testkit::Scratch;
use serde_json::Value;

pub const WAIT: Duration = Duration::from_secs(30);

/// The scene every project starts on unless a test brings its own: one box.
pub const BOX: &str = r#"(version: 1, entities: [(id: "019fe500-0000-7000-8000-000000000001", components: {"Name": "Box", "Transform": (translation:(0.0,0.0),rotation:0.0,scale:(1.0,1.0)), "Sprite": (color:(1.0,0.5,0.2,1.0),sort_order:0)})])"#;

/// A project of its own: the engine's input map, layers and font, a scene
/// holding one box, and a `build.ron` beside the assets. Answers the
/// project's folder, removed when dropped, and its assets folder.
pub fn project(name: &str) -> (Scratch, PathBuf) {
    project_with(name, BOX)
}

/// [`project`] with `scene` as its `scenes/box.ron`.
pub fn project_with(name: &str, scene: &str) -> (Scratch, PathBuf) {
    let dir = Scratch::new(&format!("fanalor-{name}-test"));
    let assets = dir.join("assets");
    let engine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    for file in [
        "default.input.ron",
        "default.layers.ron",
        "fonts/Ubuntu-Light.ttf",
    ] {
        let to = assets.join(file);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("folders");
        std::fs::copy(engine.join(file), &to).expect("copied");
    }
    std::fs::create_dir_all(assets.join("scenes")).expect("scenes");
    std::fs::write(assets.join("scenes/box.ron"), scene).expect("the scene");
    std::fs::write(
        dir.join("build.ron"),
        r#"(version: 1, name: "Bridge Test", scene: "scenes/box.ron")"#,
    )
    .expect("the manifest");
    (dir, assets)
}

/// The editor process, killed when the test ends however it ends, and the
/// file its log goes to.
pub struct Editor {
    child: Child,
    log: PathBuf,
}

impl Editor {
    /// The editor process's id: what finds its window on the display.
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// What the editor has logged so far, for a failure to show.
    pub fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_else(|e| format!("(no log: {e})"))
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        // A test failing while the editor runs — a bridge call refused, an
        // assertion on what it answered — shows what the editor logged and
        // whether it was still running: the difference between an editor
        // that crashed and one that answered wrongly.
        if std::thread::panicking() {
            let state = match self.child.try_wait() {
                Ok(Some(status)) => format!("had exited ({status})"),
                Ok(None) => "was running".to_owned(),
                Err(e) => format!("is in an unknown state ({e})"),
            };
            eprintln!("the editor {state}; it logged:\n{}", self.log());
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// What the bridge logs once it listens, before its address
/// (`fanalor-bridge`'s `server.rs`).
const LISTENING: &str = "editor bridge listening on ";

/// What the editor logs when its bridge could not listen (`launch.rs`).
const NO_BRIDGE: &str = "could not start the editor bridge";

/// The complete lines of `log`: the last one may still be being written,
/// and a port cut short (`127.0.0.1:412` of `:41234`) still parses.
fn complete_lines(log: &str) -> impl Iterator<Item = &str> {
    log.rfind('\n').map_or("", |end| &log[..end]).lines()
}

/// The address the editor's bridge listens on, once its log says so.
fn bridge_address(log: &str) -> Option<SocketAddr> {
    complete_lines(log)
        .find_map(|line| line.split_once(LISTENING))
        .and_then(|(_, address)| address.trim().parse().ok())
}

/// Starts the editor on the project and waits for its bridge — failing at
/// once if it exits first, or if it never answers. A test failing while it
/// holds the [`Editor`] — here or later — prints the editor's log.
pub fn launch(assets: &Path) -> (Editor, BridgeClient) {
    launch_on(assets, Some("scenes/box.ron"))
}

/// [`launch`] on `scene`, or on none: the editor's own start.
pub fn launch_on(assets: &Path, scene: Option<&str>) -> (Editor, BridgeClient) {
    let filter = std::env::var("RUST_LOG").unwrap_or_else(|_| "info".to_owned());
    launch_logging(assets, scene, &filter)
}

/// [`launch_on`], logging by the `RUST_LOG` filter `log`.
pub fn launch_logging(assets: &Path, scene: Option<&str>, log: &str) -> (Editor, BridgeClient) {
    let scene: Vec<&str> = scene.into_iter().collect();
    launch_with(assets, &scene, log)
}

/// Starts the editor on the project with `args` before `--bridge` (a
/// scene, `--game <manifest>`), logging by the `RUST_LOG` filter `log`,
/// and waits for its bridge as [`launch`] does.
///
/// The editor picks its bridge's port (`--bridge 0`) and the harness reads
/// it from the log: a port taken here and dropped could be any other
/// test's by the time the editor binds it, and the harness would talk to
/// that test's editor. So the harness needs `fanalor_bridge`'s `info` line
/// ("editor bridge listening on …"): `log` gets `fanalor_bridge=info`
/// appended, which a more specific directive for its module, or a `/regex`
/// filter, can still hide. An empty `log` is `info`.
pub fn launch_with(assets: &Path, args: &[&str], log: &str) -> (Editor, BridgeClient) {
    let log = if log.trim().is_empty() { "info" } else { log };
    let log_file = assets.with_file_name("editor.log");
    let stderr = std::fs::File::create(&log_file).expect("the log file");
    let args = args.iter().copied().chain(["--bridge", "0"]);
    let child = Process::new(env!("CARGO_BIN_EXE_fanalor-editor"))
        .args(args)
        .env("FANALOR_ASSET_ROOT", assets)
        // The line naming the bridge's port, whatever `log` filters out.
        .env("RUST_LOG", format!("{log},fanalor_bridge=info"))
        .stdout(Stdio::null())
        .stderr(stderr)
        .spawn()
        .expect("the editor starts");
    let mut editor = Editor {
        child,
        log: log_file,
    };
    let start = Instant::now();
    loop {
        if let Some(address) = bridge_address(&editor.log()) {
            if let Ok(client) = BridgeClient::connect(address.port(), Duration::from_secs(2)) {
                return (editor, client);
            }
        }
        // Each way `Editor`'s drop prints the log.
        if let Ok(Some(status)) = editor.child.try_wait() {
            panic!("the editor exited ({status}) before its bridge answered");
        }
        if complete_lines(&editor.log()).any(|line| line.contains(NO_BRIDGE)) {
            panic!("the editor's bridge could not listen");
        }
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "the bridge never answered (its port is read from the log, \
             `fanalor_bridge` at `info`: is RUST_LOG filtering it out?)"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

pub fn call(client: &mut BridgeClient, command: Command) -> Value {
    client
        .call(command, WAIT)
        .unwrap_or_else(|e| panic!("the bridge refused: {e}"))
}

/// Waits until the scene the editor was started on is open — its box can be
/// found — so what a test spawns is not swept away by the scene opening on
/// the editor's first frame.
pub fn wait_for_scene(client: &mut BridgeClient) {
    wait_for(client, "Box");
}

/// Waits until the scene is open: `entity` is there to be found.
pub fn wait_for(client: &mut BridgeClient, entity: &str) {
    let start = Instant::now();
    while client
        .call(
            Command::Rename {
                entity: entity.to_owned(),
                name: entity.to_owned(),
            },
            WAIT,
        )
        .is_err()
    {
        assert!(start.elapsed() < WAIT, "the scene never opened");
        std::thread::sleep(Duration::from_millis(200));
    }
}
