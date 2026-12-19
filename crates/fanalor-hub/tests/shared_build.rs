//! The Hub's builds with real cargo, on a toy engine tagged in a git
//! repository: two projects on one version compile the engine once, a
//! project never gets another's build of a member of the same name, and
//! the editor is launched detached in the folders it was built in.

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use common::{build, cargo, editor_of, says, toy_engine, toy_project, TAG};
use fanalor_hub::build::BuildFolders;
use fanalor_hub::launch::Launch;
use fanalor_hub::paths::HubPaths;
use fanalor_hub::projects::layout;
use fanalor_testkit::Scratch;

/// The engine's compiled library in the version's shared folder, wherever
/// this cargo's layout puts it (`deps/`, or `build/<package>/<hash>/`).
fn engine_rlibs(hub: &HubPaths) -> Vec<(PathBuf, SystemTime)> {
    let mut found = Vec::new();
    let mut folders = vec![hub.build_dir(TAG)];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                folders.push(path);
            } else if name.starts_with("libfanalor_core") && name.ends_with(".rlib") {
                let modified = path.metadata().and_then(|m| m.modified()).expect("dated");
                found.push((path, modified));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn two_projects_on_1_version_compile_the_engine_once_and_keep_their_own_3_crates() {
    let dir = Scratch::new("hub-shared");
    let url = toy_engine(&dir.join("engine"));
    let hub = HubPaths::at(dir.join("hub"));
    let (alpha, beta) = (dir.join("alpha"), dir.join("beta"));
    toy_project(&alpha, &url, "alpha", "alpha-editor", "Alpha");
    toy_project(&beta, &url, "beta", "beta-editor", "Beta");

    let first = build(&alpha, &hub);
    let alpha_editor = editor_of(&first);
    assert_eq!((first.done, first.total), (3, 3), "engine, game, editor");
    assert_eq!(
        alpha_editor,
        alpha.join("target/debug").join(exe("alpha-editor"))
    );
    let engine = engine_rlibs(&hub);
    assert_eq!(engine.len(), 1, "{engine:?}");

    let second = build(&beta, &hub);
    let beta_editor = editor_of(&second);
    assert_eq!((second.done, second.total), (3, 3));
    assert_eq!(
        engine_rlibs(&hub),
        engine,
        "the engine was reused, not rebuilt"
    );
    assert!(says(&alpha_editor).starts_with("Alpha toy"));
    assert!(says(&beta_editor).starts_with("Beta toy"));
    assert!(!beta.join("target/debug").join(exe("alpha-editor")).exists());
}

#[test]
fn a_project_with_the_same_2_member_names_gets_its_own_build_not_the_others() {
    let dir = Scratch::new("hub-same-names");
    let url = toy_engine(&dir.join("engine"));
    let hub = HubPaths::at(dir.join("hub"));
    let (first, second) = (dir.join("first"), dir.join("second"));
    toy_project(&first, &url, "same", "same-editor", "First");
    toy_project(&second, &url, "same", "same-editor", "Second");
    // The second's sources older than the first's build: cargo, judging by
    // file times, would call the first's build of `same` fresh for it.
    for file in ["game/src/lib.rs", "editor/src/main.rs"] {
        let past = SystemTime::UNIX_EPOCH + Duration::from_secs(1_577_836_800);
        std::fs::File::options()
            .write(true)
            .open(second.join(file))
            .and_then(|f| f.set_modified(past))
            .expect("dated");
    }

    let built = editor_of(&build(&first, &hub));
    assert!(says(&built).starts_with("First"), "{}", says(&built));
    let built = editor_of(&build(&second, &hub));
    assert!(says(&built).starts_with("Second"), "{}", says(&built));
    let built = editor_of(&build(&first, &hub));
    assert!(says(&built).starts_with("First"), "{}", says(&built));
}

#[test]
fn a_build_by_another_projects_editor_outside_the_hub_is_not_taken_for_the_first_s() {
    let dir = Scratch::new("hub-hot-reload");
    let url = toy_engine(&dir.join("engine"));
    let hub = HubPaths::at(dir.join("hub"));
    let (first, second) = (dir.join("first"), dir.join("second"));
    toy_project(&first, &url, "same", "same-editor", "First");
    toy_project(&second, &url, "same", "same-editor", "Second");
    let built = editor_of(&build(&first, &hub));
    assert!(says(&built).starts_with("First"), "{}", says(&built));
    // The second's sources edited after that build, so cargo rebuilds them
    // for it — and then calls that build fresh for the first, whose
    // sources are older than it.
    for file in ["game/src/lib.rs", "editor/src/main.rs"] {
        let later = SystemTime::now() + Duration::from_secs(2);
        std::fs::File::options()
            .write(true)
            .open(second.join(file))
            .and_then(|f| f.set_modified(later))
            .expect("dated");
    }

    // The second's editor, launched by the Hub, rebuilds its game the way
    // hot reload does: cargo in the same folders, the Hub never told.
    let layout = layout::read(&second).expect("a project");
    let folders = BuildFolders::for_project(&second, &layout.engine, &hub);
    let status = std::process::Command::new(cargo())
        .current_dir(&second)
        .envs(folders.env())
        .args(["build", "--quiet", "-p", "same", "-p", "same-editor"])
        .status()
        .expect("cargo runs");
    assert!(status.success());

    let built = editor_of(&build(&first, &hub));
    assert!(says(&built).starts_with("First"), "{}", says(&built));
}

#[test]
fn the_editor_is_launched_with_its_game_and_the_folders_it_was_built_in_within_30_s() {
    let dir = Scratch::new("hub-launch");
    let url = toy_engine(&dir.join("engine"));
    let hub = HubPaths::at(dir.join("hub"));
    let project = dir.join("gamma");
    toy_project(&project, &url, "gamma", "gamma-editor", "Gamma");
    let editor = editor_of(&build(&project, &hub));

    let layout = layout::read(&project).expect("a project");
    let launch = Launch {
        editor,
        project: project.clone(),
        manifest: layout.manifest.clone(),
        folders: BuildFolders::for_project(&project, &layout.engine, &hub),
        log: hub.editor_log(&project, &layout.name),
        cargo: cargo(),
        extra: vec!["--bridge".to_owned(), "7798".to_owned()],
    };
    let mut running = launch.start().expect("started");
    let start = Instant::now();
    while running.is_running() {
        assert!(start.elapsed() < Duration::from_secs(30), "never ended");
        std::thread::sleep(Duration::from_millis(20));
    }
    let log = std::fs::read_to_string(hub.editor_log(&project, "Gamma")).expect("its log");
    let manifest = project.join("game").join("build.ron");
    let expected = format!(
        "Gamma toy [\"--game\", {:?}, \"--bridge\", \"7798\"] {}",
        manifest.display().to_string(),
        hub.build_dir(TAG).display()
    );
    let mut lines = log.lines();
    assert_eq!(lines.next(), Some(expected.as_str()));
    // The cargo the Hub built it with, for the editor's own hot reload.
    assert_eq!(
        lines.next(),
        Some(format!("cargo {}", cargo().display()).as_str())
    );
}

fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}
