//! The Hub's actions end to end on the toy engine: a project made, listed,
//! built and opened; a folder that is no project refused; a project on
//! a path engine refused an upgrade; a project removed from the list and
//! left on disk.

mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{cargo, toy_engine, toy_project, TAG};
use fanalor_hub::engine::EngineSource;
use fanalor_hub::generator::{Dimension, Generator, NewProject};
use fanalor_hub::hub::Hub;
use fanalor_hub::jobs::Finished;
use fanalor_hub::paths::HubPaths;
use fanalor_hub::projects::ProjectList;
use fanalor_hub::toolchain::Toolchain;
use fanalor_testkit::scratch_root;

/// Makes toy projects in place of 184's template: the game is the name
/// in lower case, its editor `<game>-editor`.
struct ToyTemplate;

impl Generator for ToyTemplate {
    fn check_name(&self, name: &str, _dimension: Dimension) -> Result<(), String> {
        if name.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ') && !name.trim().is_empty() {
            Ok(())
        } else {
            Err(format!("{name:?}: letters, digits and spaces only"))
        }
    }

    fn generate(&self, request: &NewProject) -> Result<std::path::PathBuf, String> {
        let EngineSource::Git { url, .. } = &request.engine else {
            return Err("the toy template takes a git engine".to_owned());
        };
        let game = request.name.to_lowercase().replace(' ', "-");
        let folder = request.folder();
        toy_project(
            &folder,
            url,
            &game,
            &format!("{game}-editor"),
            &request.name,
        );
        Ok(folder)
    }
}

fn hub(root: &Path) -> Hub {
    let toolchain = Ok(Toolchain {
        cargo: cargo(),
        rustup: None,
    });
    Hub::with(
        HubPaths::at(root.join("hub")),
        toolchain,
        Arc::new(ToyTemplate),
    )
}

/// Polls `hub` until `done` holds, at most `limit`.
fn wait(hub: &mut Hub, limit: Duration, what: &str, done: impl Fn(&Hub) -> bool) {
    let start = Instant::now();
    while !done(hub) {
        assert!(start.elapsed() < limit, "{what}: not within {limit:?}");
        hub.poll();
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_made_project_is_listed_built_and_opened_with_1_game_within_5_minutes() {
    let root = scratch_root();
    let url = toy_engine(&root.join("engine"));
    let mut hub = hub(&root);
    hub.editor_args = vec!["--marker".to_owned()];
    let request = NewProject {
        name: "Toy One".to_owned(),
        title: None,
        dimension: Dimension::D3,
        parent: root.to_path_buf(),
        engine: EngineSource::Git {
            url,
            tag: TAG.to_owned(),
        },
    };
    let folder = request.folder();
    hub.create(request).expect("made");

    let limit = Duration::from_secs(300);
    wait(&mut hub, limit, "the new project's build", |hub| {
        hub.task(&folder).is_some_and(|t| t.is_finished())
    });
    let state = hub.task(&folder).and_then(|t| t.state()).expect("it ran");
    assert!(
        matches!(state.outcome, Some(Ok(Finished::Editor(_)))),
        "{:?}\n{}",
        state.outcome,
        state.output.join("\n")
    );
    assert!(
        state.done > 0 && state.done == state.total,
        "{}/{}",
        state.done,
        state.total
    );
    assert_eq!(hub.rows().len(), 1);
    assert_eq!(hub.rows()[0].project.name, "Toy One");
    assert!(
        hub.rows()[0].project.last_opened.is_none(),
        "made, not opened"
    );

    hub.open(&folder);
    let refused = hub
        .upgrade(&folder, TAG, true)
        .expect_err("no upgrade under a running build");
    assert!(refused.contains("running"), "{refused}");
    let log = hub.paths().editor_log(&folder, "Toy One");
    wait(&mut hub, limit, "the editor's line in its log", |_| {
        std::fs::read_to_string(&log).is_ok_and(|text| text.contains("Toy One toy"))
    });
    let said = std::fs::read_to_string(&log).expect("its log");
    let manifest = folder.join("game").join("build.ron");
    assert!(
        said.contains(&format!("{:?}", manifest.display().to_string())),
        "{said}"
    );
    assert!(
        said.contains("\"--game\"") && said.contains("\"--marker\""),
        "{said}"
    );
    assert!(hub.rows()[0].project.last_opened.is_some(), "opened now");

    let saved = ProjectList::load(hub.paths().projects_file()).expect("saved");
    assert!(
        saved.projects()[0].last_opened.is_some(),
        "the list on disk says so too"
    );
}

#[test]
fn a_folder_that_is_no_project_and_a_bad_name_are_refused_writing_0_files() {
    let root = scratch_root();
    let mut hub = hub(&root);
    let empty = root.join("empty");
    std::fs::create_dir_all(&empty).expect("folder");

    let refused = hub.add_existing(&empty).expect_err("no project in it");
    assert!(refused.contains("Cargo.toml"), "{refused}");
    let request = NewProject {
        name: "bad/name".to_owned(),
        title: None,
        dimension: Dimension::D2,
        parent: root.to_path_buf(),
        engine: EngineSource::Path(root.join("engine")),
    };
    let refused = hub
        .create(request)
        .expect_err("a name the template refuses");
    assert!(refused.contains("letters"), "{refused}");
    let request = NewProject {
        name: "empty".to_owned(),
        title: None,
        dimension: Dimension::D2,
        parent: root.to_path_buf(),
        engine: EngineSource::Path(root.join("engine")),
    };
    let refused = hub.create(request).expect_err("its folder is there");
    assert!(refused.contains("there already"), "{refused}");

    let engine = root.join("engine");
    let request = NewProject {
        name: "inside".to_owned(),
        title: None,
        dimension: Dimension::D2,
        parent: engine.join("games"),
        engine: EngineSource::Path(engine.clone()),
    };
    let refused = hub
        .create(request)
        .expect_err("a folder inside its path engine");
    assert!(
        refused.contains("inside the engine's repository"),
        "{refused}"
    );

    assert!(hub.rows().is_empty());
    assert_eq!(std::fs::read_dir(&empty).expect("folder").count(), 0);
    assert!(!root.join("bad").exists() && !engine.exists());
}

#[test]
fn a_project_on_a_path_engine_is_refused_an_upgrade_before_any_job() {
    let root = scratch_root();
    let folder = root.join("on-path");
    toy_project(
        &folder,
        "file:///nowhere",
        "on-path",
        "on-path-editor",
        "On Path",
    );
    let manifest = folder.join("Cargo.toml");
    let text = std::fs::read_to_string(&manifest).expect("its manifest");
    let engine = root.join("engine").join("crates").join("fanalor-core");
    let line = format!(
        "fanalor-core = {{ path = {:?} }}",
        engine.display().to_string()
    );
    let moved = text
        .lines()
        .map(|l| {
            if l.starts_with("fanalor-core") {
                line.as_str()
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&manifest, &moved).expect("write");
    let mut hub = hub(&root);
    hub.add_existing(&folder).expect("a standalone project");
    wait(
        &mut hub,
        Duration::from_secs(120),
        "its failed prepare",
        |hub| hub.task(&folder).is_none_or(|t| t.is_finished()),
    );

    let refused = hub
        .upgrade(&folder, TAG, true)
        .expect_err("a path engine has no tag to move");
    assert!(refused.contains("its engine is a path"), "{refused}");
    assert!(hub.task(&folder).is_none_or(|t| t.is_finished()), "no job");
    assert_eq!(
        std::fs::read_to_string(&manifest).expect("its manifest"),
        moved
    );
}

#[test]
fn a_removed_project_leaves_the_list_and_keeps_its_1_folder() {
    let root = scratch_root();
    let folder = root.join("kept");
    toy_project(&folder, "file:///nowhere", "kept", "kept-editor", "Kept");
    let toolchain = Err(fanalor_hub::toolchain::find_in(
        fanalor_core::saves::dir::Platform::Unix,
        Some(std::ffi::OsStr::new("")),
        |_| None,
    )
    .expect_err("an empty PATH and no home finds no cargo"));
    let mut hub = Hub::with(
        HubPaths::at(root.join("hub")),
        toolchain,
        Arc::new(ToyTemplate),
    );

    hub.add_existing(&folder).expect("a standalone project");
    assert_eq!(hub.rows().len(), 1);
    assert!(hub.task(&folder).is_none(), "no Rust: nothing prepared");
    hub.remove(&folder).expect("a writable list");

    assert!(hub.rows().is_empty());
    let saved = ProjectList::load(hub.paths().projects_file()).expect("saved");
    assert!(saved.projects().is_empty());
    assert!(folder.join("Cargo.toml").is_file() && folder.join("game/build.ron").is_file());
}
