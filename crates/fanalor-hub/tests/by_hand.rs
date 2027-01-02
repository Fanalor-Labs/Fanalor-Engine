//! What an upgrade leaves to change by hand, on the toy engine: said once,
//! apart from the output, and kept over each later build until it is done.

mod common;

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{cargo, toy_engine, toy_project, TAG};
use fanalor_hub::generator::EngineTemplate;
use fanalor_hub::hub::Hub;
use fanalor_hub::paths::HubPaths;
use fanalor_hub::projects::ProjectList;
use fanalor_hub::toolchain::Toolchain;
use fanalor_testkit::scratch_root;

/// The toy engine's next release.
const NEXT: &str = "v0.0.2";

/// Gives the project at `folder` a `cargo xtask` that says each line of its
/// `left.txt` by hand, under a flood of other output, and fails `--check` on
/// any, as the engine's does.
fn toy_xtask(folder: &Path) {
    let write = |name: &str, text: &str| {
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().expect("in a folder")).expect("folder");
        std::fs::write(path, text).expect("write");
    };
    let root = std::fs::read_to_string(folder.join("Cargo.toml")).expect("its workspace");
    write(
        "Cargo.toml",
        &root.replace("\"editor\"]", "\"editor\", \"xtask\"]"),
    );
    write(
        ".cargo/config.toml",
        "[alias]\nxtask = \"run --quiet --package xtask --\"\n",
    );
    write(
        "xtask/Cargo.toml",
        "[package]\nname = \"xtask\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    write(
        "xtask/src/main.rs",
        r#"fn main() {
    let left = std::fs::read_to_string("left.txt").unwrap_or_default();
    left.lines().for_each(|line| println!("by hand: {line}"));
    (0..3000).for_each(|i| println!("migrated {i}.ron"));
    if !left.is_empty() && std::env::args().any(|arg| arg == "--check") {
        std::process::exit(1);
    }
}
"#,
    );
}

/// Polls `hub` until the task of the project at `folder` ends well.
fn built(hub: &mut Hub, folder: &Path) {
    let start = Instant::now();
    while !hub.task(folder).is_some_and(|task| task.is_finished()) {
        assert!(start.elapsed() < Duration::from_secs(300), "the build hung");
        hub.poll();
        std::thread::sleep(Duration::from_millis(20));
    }
    let state = hub
        .task(folder)
        .and_then(|task| task.state())
        .expect("it ran");
    assert!(
        matches!(state.outcome, Some(Ok(_))),
        "{:?}\n{}",
        state.outcome,
        state.output.join("\n")
    );
}

#[test]
fn a_line_left_by_hand_is_said_once_and_kept_over_a_build_until_it_is_done() {
    let root = scratch_root();
    let engine = root.join("engine");
    let url = toy_engine(&engine);
    let tagged = Command::new("git")
        .args(["tag", NEXT, TAG])
        .current_dir(&engine)
        .status()
        .expect("git runs");
    assert!(tagged.success());
    let folder = root.join("toy");
    toy_project(&folder, &url, "toy", "toy-editor", "Toy");
    toy_xtask(&folder);
    let left = ["a.material.ron: 6 textures", "b.material.ron: gone.wgsl"];
    std::fs::write(folder.join("left.txt"), left.join("\n")).expect("write");

    // Listed already: adding it would build it on the version it leaves.
    let paths = HubPaths::at(root.join("hub"));
    let mut list = ProjectList::empty(paths.projects_file());
    list.add(fanalor_hub::projects::Project::new("Toy", &folder))
        .expect("the first");
    list.save().expect("saved");
    let toolchain = Ok(Toolchain {
        cargo: cargo(),
        rustup: None,
    });
    let mut hub = Hub::with(paths, toolchain, Arc::new(EngineTemplate));

    // In no git repository, so `migrate --check` runs before `migrate`.
    hub.upgrade(&folder, NEXT, true).expect("it starts");
    built(&mut hub, &folder);
    assert_eq!(hub.by_hand(&folder), left);

    std::fs::write(folder.join("left.txt"), left[1]).expect("write");
    hub.open(&folder);
    built(&mut hub, &folder);
    assert_eq!(hub.by_hand(&folder), &left[1..], "the one not done");

    // The toy editor says its line and ends; an open one is not built again.
    std::fs::write(folder.join("left.txt"), "").expect("write");
    let start = Instant::now();
    while hub.editor(&folder).is_some() && start.elapsed() < Duration::from_secs(30) {
        hub.poll();
        std::thread::sleep(Duration::from_millis(20));
    }
    hub.open(&folder);
    built(&mut hub, &folder);
    assert!(
        hub.by_hand(&folder).is_empty(),
        "{:?}",
        hub.by_hand(&folder)
    );
}
