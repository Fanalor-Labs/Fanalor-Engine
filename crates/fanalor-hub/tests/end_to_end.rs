//! The Hub over stage 184's real template, end to end, on a `file://`
//! repository holding this checkout's committed files with a release tag:
//! a 3D project made on that tag, built with its progress shown into the
//! tag's shared build folder, its editor launched under a display with its
//! bridge and answering, and a change to the game hot-reloaded by that
//! editor — the set the Hub built, into the same folders, without the
//! engine compiled again. And the numbers the decision's "Measurements"
//! records: two projects on the tag, one upgraded to the next.
//!
//! Each builds the engine's editor (minutes) and launches it: ignored by
//! default. Under Xvfb with a software Vulkan driver, one at a time:
//!
//!   xvfb-run -a cargo test -p fanalor-hub --test end_to_end -- --ignored --test-threads=1
//!
//! Both need this checkout's work committed: they copy its `HEAD`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use fanalor_bridge::{BridgeClient, Command};
use fanalor_hub::build::metadata::from_json;
use fanalor_hub::build::owners::{units, Units};
use fanalor_hub::build::{run, BuildPlan};
use fanalor_hub::engine::EngineSource;
use fanalor_hub::generator::{Dimension, EngineTemplate, NewProject};
use fanalor_hub::hub::Hub;
use fanalor_hub::jobs::{Finished, Job};
use fanalor_hub::paths::HubPaths;
use fanalor_hub::projects::{layout, Layout};
use fanalor_hub::toolchain::Toolchain;
use fanalor_testkit::Scratch;
use serde_json::Value;

/// The longest a clean build of the engine's editor may take here.
const BUILD: Duration = Duration::from_secs(3600);
/// The longest the editor may take to answer, or to load its game.
const ANSWER: Duration = Duration::from_secs(120);
/// The longest a hot reload of the game alone may take.
const RELOAD: Duration = Duration::from_secs(600);

/// This checkout's root: the engine the projects are made on.
fn engine_root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::canonicalize(&root).expect("the engine's checkout")
}

fn cargo() -> PathBuf {
    std::env::var_os("CARGO").map_or_else(|| PathBuf::from("cargo"), PathBuf::from)
}

fn hub(paths: HubPaths) -> Hub {
    let toolchain = Ok(Toolchain {
        cargo: cargo(),
        rustup: None,
    });
    Hub::with(paths, toolchain, Arc::new(EngineTemplate))
}

/// Polls `hub` until the task for `folder` ends, at most `limit`; every
/// `(done, total)` it showed on the way, and how the task ended.
fn finish(hub: &mut Hub, folder: &Path, limit: Duration) -> (Vec<(usize, usize)>, Finished) {
    let start = Instant::now();
    let mut shown: Vec<(usize, usize)> = Vec::new();
    loop {
        hub.poll();
        let task = hub.task(folder).expect("a task for the project");
        if let Some(state) = task.state() {
            if shown.last() != Some(&(state.done, state.total)) {
                shown.push((state.done, state.total));
            }
        }
        if task.is_finished() {
            let state = task.state().expect("it ran");
            match &state.outcome {
                Some(Ok(finished)) => return (shown, finished.clone()),
                other => panic!("{other:?}\n{}", state.output.join("\n")),
            }
        }
        assert!(
            start.elapsed() < limit,
            "{}: not within {limit:?}",
            task.title()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// An editor the Hub started, stopped when the test ends however it ends:
/// the Hub leaves editors open on purpose.
struct Stopped(u32);

impl Drop for Stopped {
    fn drop(&mut self) {
        let _ = std::process::Command::new("kill")
            .arg(self.0.to_string())
            .status();
    }
}

/// What the editor's bridge logs once it listens, before its address
/// (`fanalor-bridge`'s `server.rs`).
const LISTENING: &str = "editor bridge listening on ";

/// Waits for the editor's bridge — started with `--bridge 0`, on the port
/// its log names — reading `log` on failure. The editor picks the port: one
/// taken here and dropped could be another program's by the time the
/// editor binds it.
fn connect(log: &Path) -> BridgeClient {
    let start = Instant::now();
    loop {
        // Complete lines only: the last may still be being written, and a
        // port cut short still parses.
        let text = read(log);
        let complete = text.rfind('\n').map_or("", |end| &text[..end]);
        let address = complete.lines().find_map(|line| {
            let (_, address) = line.split_once(LISTENING)?;
            address.trim().parse::<std::net::SocketAddr>().ok()
        });
        if let Some(client) =
            address.and_then(|at| BridgeClient::connect(at.port(), Duration::from_secs(2)).ok())
        {
            return client;
        }
        assert!(
            start.elapsed() < ANSWER,
            "the bridge never answered (its port is read from the log, at `info`: \
             is RUST_LOG filtering it out?):\n{}",
            read(log)
        );
        std::thread::sleep(Duration::from_millis(300));
    }
}

fn read(log: &Path) -> String {
    std::fs::read_to_string(log).unwrap_or_else(|e| format!("(no log: {e})"))
}

/// Asks the editor's status until `ready` holds.
fn status_until(client: &mut BridgeClient, log: &Path, what: &str, ready: impl Fn(&Value) -> bool) {
    let start = Instant::now();
    loop {
        let status = client
            .call(Command::Status, ANSWER)
            .unwrap_or_else(|e| panic!("the bridge refused: {e}\n{}", read(log)));
        if ready(&status) {
            return;
        }
        assert!(
            start.elapsed() < RELOAD,
            "{what}, never: {status}\n{}",
            read(log)
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Each engine crate's files in the build folder `build`: what compiling
/// it again would change.
fn engine_units(build: &Path) -> Vec<(String, Units)> {
    ["fanalor-core", "fanalor-render", "fanalor-editor"]
        .map(|name| (name.to_owned(), units(build, name)))
        .into()
}

/// The `--package` values of the line the editor logs as its hot reload
/// starts (`rebuilding <game>: cargo build --lib --package …`) in `log`, the
/// part of its log written since the game was changed.
fn reload_packages(log: &str) -> Vec<String> {
    let line = log
        .lines()
        .find(|line| line.contains("rebuilding ") && line.contains(": cargo build"))
        .expect("the editor logged its rebuild");
    let words: Vec<&str> = line.split_whitespace().collect();
    let mut packages: Vec<String> = words
        .windows(2)
        .filter(|w| w[0] == "--package")
        .map(|w| w[1].to_owned())
        .collect();
    packages.sort();
    packages
}

/// The members the Hub builds for the project at `folder`, from `cargo
/// metadata` as its build reads them.
fn hub_set(folder: &Path, layout: &Layout) -> Vec<String> {
    let output = std::process::Command::new(cargo())
        .args(["metadata", "--format-version", "1"])
        .current_dir(folder)
        .output()
        .expect("cargo metadata runs");
    assert!(output.status.success());
    let json: Value = serde_json::from_slice(&output.stdout).expect("its JSON");
    from_json(&json, &layout.game_package, &layout.editor_package)
        .expect("the project's metadata")
        .packages
}

/// Appends a comment to the game's `lib.rs`: a change its editor rebuilds.
fn touch_game(project: &Path) {
    let lib = project.join("game/src/lib.rs");
    let mut text = std::fs::read_to_string(&lib).expect("the game's lib.rs");
    text.push_str("\n// Changed by the Hub's end-to-end test.\n");
    std::fs::write(&lib, text).expect("written");
}

/// Builds `folder` as the Hub does, outside a task: the time it took.
fn build_again(folder: &Path, paths: &HubPaths) -> Duration {
    let layout = layout::read(folder).expect("a project");
    let plan = BuildPlan::new(folder, &layout, paths);
    let cargo = cargo();
    let started = Instant::now();
    let mut job = Job::spawn("build", folder, move |reporter| {
        run(reporter, &cargo, &plan).map(Finished::Editor)
    });
    while !job.is_finished() {
        assert!(started.elapsed() < BUILD, "the build hung");
        job.poll();
        std::thread::sleep(Duration::from_millis(50));
    }
    let state = job.state();
    assert!(
        matches!(state.outcome, Some(Ok(_))),
        "{:?}\n{}",
        state.outcome,
        state.output.join("\n")
    );
    started.elapsed()
}

fn git(folder: &Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args(["-c", "user.name=Hub", "-c", "user.email=hub@example.com"])
        .args(args)
        .current_dir(folder)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

/// This checkout's committed files as a repository of their own at
/// `engine`, one commit: a clone would carry a shallow checkout's
/// missing history, which cargo cannot fetch from.
fn copy_of_head(engine: &Path) {
    std::fs::create_dir_all(engine).expect("the engine's folder");
    let mut archive = std::process::Command::new("git")
        .args(["archive", "--format=tar", "HEAD"])
        .current_dir(engine_root())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("git archive runs");
    let tar = archive.stdout.take().expect("its output");
    let status = std::process::Command::new("tar")
        .arg("-x")
        .current_dir(engine)
        .stdin(tar)
        .status()
        .expect("tar runs");
    assert!(status.success() && archive.wait().expect("git archive ends").success());
    git(engine, &["init", "--quiet"]);
    git(engine, &["add", "--all"]);
    git(engine, &["commit", "--quiet", "-m", "the engine"]);
}

/// A copy of this checkout at `<dir>/engine` tagged with this release's
/// tag: its `file://` URL and the tag.
fn tagged_engine(dir: &Path) -> (PathBuf, String, String) {
    let engine = dir.join("engine");
    copy_of_head(&engine);
    let tag = format!("v{}", env!("CARGO_PKG_VERSION"));
    git(&engine, &["tag", &tag]);
    // `/` separators and `file:///C:/…` on Windows: TOML reads `\` as escapes.
    let path = engine.to_string_lossy().replace('\\', "/");
    let url = if path.starts_with('/') {
        format!("file://{path}")
    } else {
        format!("file:///{path}")
    };
    (engine, url, tag)
}

/// The lines of the editor's startup that say the Hub built another set
/// than its hot reload builds: the editor repairing the game it was
/// handed, or rebuilding it before any change.
const REPAIRS: [&str; 2] = ["building the game with this editor", "rebuilding "];

#[test]
#[ignore = "builds the engine's editor and launches it: minutes, a display and a GPU adapter"]
fn a_3d_project_on_a_git_tag_is_made_built_opened_and_hot_reloaded_in_its_shared_build() {
    let dir = Scratch::new("hub-end-to-end");
    let (_engine, url, tag) = tagged_engine(&dir);
    let paths = HubPaths::at(dir.join("hub"));
    let mut hub = hub(paths.clone());
    let request = NewProject {
        name: "hub-trial".to_owned(),
        title: None,
        dimension: Dimension::D3,
        parent: dir.to_path_buf(),
        engine: EngineSource::Git {
            url,
            tag: tag.clone(),
        },
    };
    let folder = request.folder();
    let started = Instant::now();
    hub.create(request).expect("made");
    let (shown, finished) = finish(&mut hub, &folder, BUILD);
    eprintln!("measure: clean build on a git tag {:?}", started.elapsed());
    let Finished::Editor(editor) = finished;
    assert!(editor.ends_with("hub-trial-editor"), "{}", editor.display());
    assert!(
        editor.starts_with(folder.join("target")),
        "{}",
        editor.display()
    );
    // Progress shown as it went, ending at all of it.
    let (done, total) = *shown.last().expect("progress");
    assert!(
        shown.len() > 10 && done == total && total > 100,
        "{shown:?}"
    );
    // Compiled in the tag's shared folder, its owners recorded there; the
    // project's own target/ holds no engine crate.
    let layout = layout::read(&folder).expect("a project");
    let build = BuildPlan::new(&folder, &layout, &paths).folders.build;
    assert_eq!(build, paths.build_dir(&tag));
    assert!(build.join("owners.ron").is_file(), "{}", build.display());
    let engine_before = engine_units(&build);
    assert!(engine_before.iter().all(|(_, units)| !units.is_empty()));
    let in_target = || engine_units(&folder.join("target"));
    assert!(in_target().iter().all(|(_, units)| units.is_empty()));

    hub.editor_args = vec!["--bridge".to_owned(), "0".to_owned()];
    let reopened = Instant::now();
    hub.open(&folder);
    finish(&mut hub, &folder, BUILD);
    eprintln!("measure: reopen on a git tag {:?}", reopened.elapsed());
    hub.poll();
    let running = hub.editor(&folder).expect("the editor launched");
    let _stop = Stopped(running.id());
    let log = paths.editor_log(&folder, &layout.name);
    let mut client = connect(&log);
    status_until(&mut client, &log, "the game loaded", |status| {
        !status["game"]["loaded"].is_null() && status["game"]["building"] == false
    });
    // The game the Hub built is the one the editor loads: not rebuilt.
    let before = read(&log);
    for repair in REPAIRS {
        assert!(!before.contains(repair), "{repair:?} at startup:\n{before}");
    }

    // The editor's hot reload, in the folders the Hub built in: the game
    // alone compiled again, its library loaded, no engine crate touched.
    let at = before.len();
    let since = || read(&log).get(at..).unwrap_or_default().to_owned();
    let reloading = Instant::now();
    touch_game(&folder);
    let start = Instant::now();
    while !since().contains("the game was rebuilt; swapping it in") {
        assert!(start.elapsed() < RELOAD, "no hot reload:\n{}", read(&log));
        std::thread::sleep(Duration::from_millis(100));
    }
    eprintln!("measure: hot reload {:?}", reloading.elapsed());
    status_until(&mut client, &log, "the reloaded game loaded", |status| {
        !status["game"]["loaded"].is_null()
            && status["game"]["problem"].is_null()
            && status["game"]["building"] == false
    });
    assert_eq!(
        engine_units(&build),
        engine_before,
        "the engine was compiled again"
    );
    assert!(in_target().iter().all(|(_, units)| units.is_empty()));
    // The set the Hub built is the set the editor rebuilt.
    let rebuilt = reload_packages(&since());
    assert_eq!(rebuilt, ["hub-trial", "hub-trial-editor"]);
    assert_eq!(hub_set(&folder, &layout), rebuilt);
}

/// The tag after `tag` (`v0.5.3` → `v0.5.4`): the next local release.
fn next_patch(tag: &str) -> String {
    let (head, patch) = tag.rsplit_once('.').expect("vMAJOR.MINOR.PATCH");
    let patch: u32 = patch.parse().expect("a released version's patch");
    format!("{head}.{}", patch + 1)
}

/// The environment that changes what and how cargo compiles, printed
/// beside the numbers: the Hub's cargo inherits it.
fn print_environment() {
    for name in ["CARGO_INCREMENTAL", "CARGO_PROFILE_DEV_DEBUG", "RUSTFLAGS"] {
        eprintln!("measure: {name}={:?}", std::env::var(name).ok());
    }
}

#[test]
#[ignore = "builds the engine's editor three times: an hour, and this checkout committed"]
fn two_projects_on_a_git_engine_share_its_build_and_1_upgrades_between_2_local_tags() {
    print_environment();
    let dir = Scratch::new("hub-measure");
    let (engine, url, first) = tagged_engine(&dir);
    let second = next_patch(&first);
    let core = engine.join("crates/fanalor-core/src/lib.rs");
    let mut text = std::fs::read_to_string(&core).expect("fanalor-core");
    text.push_str("\n// The next local release.\n");
    std::fs::write(&core, text).expect("written");
    git(&engine, &["commit", "--quiet", "-am", "next"]);
    git(&engine, &["tag", &second]);

    let paths = HubPaths::at(dir.join("hub"));
    let mut hub = hub(paths.clone());
    let make = |hub: &mut Hub, name: &str| {
        let request = NewProject {
            name: name.to_owned(),
            title: None,
            dimension: Dimension::D3,
            parent: dir.to_path_buf(),
            engine: EngineSource::Git {
                url: url.clone(),
                tag: first.clone(),
            },
        };
        let folder = request.folder();
        let started = Instant::now();
        hub.create(request).expect("made");
        finish(hub, &folder, BUILD);
        (folder, started.elapsed())
    };
    let (a, clean) = make(&mut hub, "trial-a");
    eprintln!("measure: clean build of a new project {clean:?}");
    let shared = paths.build_dir(&first);
    let engine_after_a = engine_units(&shared);
    assert!(engine_after_a.iter().all(|(_, units)| !units.is_empty()));
    let (_b, second_project) = make(&mut hub, "trial-b");
    eprintln!("measure: a second project on the same version {second_project:?}");
    assert_eq!(
        engine_units(&shared),
        engine_after_a,
        "the second project compiled an engine crate"
    );
    eprintln!(
        "measure: reopening with nothing changed {:?}",
        build_again(&a, &paths)
    );
    touch_game(&a);
    eprintln!(
        "measure: after a game-only edit {:?}",
        build_again(&a, &paths)
    );

    // Made on this release's tag, the project took the lock fanalor-build
    // carries; the next tag's lock is read from the engine's repository.
    let started = Instant::now();
    hub.upgrade(&a, &second, true).expect("an upgrade starts");
    finish(&mut hub, &a, BUILD);
    eprintln!(
        "measure: upgrade {first} to {second} {:?}",
        started.elapsed()
    );
    let output = hub
        .task(&a)
        .and_then(|task| task.state())
        .map(|state| state.output.join("\n"))
        .unwrap_or_default();
    assert!(
        output.contains("Its lock, read from the engine's repository."),
        "{output}"
    );
    let manifest = std::fs::read_to_string(a.join("Cargo.toml")).expect("manifest");
    assert!(
        manifest.contains(&format!("tag = \"{second}\"")),
        "{manifest}"
    );
    assert!(a.join(".fanalor/upgrade-backups").is_dir(), "backed up");
}
