//! A toy engine in a git repository of its own, and projects pinned to its
//! tag, shaped as stage 184's standalone projects: real cargo builds of a
//! few lines each, so the Hub's builds are tested end to end in seconds.

// Each test file uses its own part of the helpers.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use fanalor_hub::build::{self, BuildPlan};
use fanalor_hub::jobs::{Finished, Job, JobState};
use fanalor_hub::paths::HubPaths;
use fanalor_hub::projects::layout;

/// The tag the toy engine is released at.
pub const TAG: &str = "v0.0.1";

/// `cargo`: the one running these tests.
pub fn cargo() -> PathBuf {
    std::env::var_os("CARGO").map_or_else(|| PathBuf::from("cargo"), PathBuf::from)
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("in a folder")).expect("folder");
    std::fs::write(path, text).expect("write");
}

fn git(folder: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "user.name=Hub Test", "-c", "user.email=hub@test"])
        .args(args)
        .current_dir(folder)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A toy engine at `folder`: one crate, `fanalor-core`, committed and
/// tagged [`TAG`]; its URL.
pub fn toy_engine(folder: &Path) -> String {
    write(
        &folder.join("Cargo.toml"),
        "[workspace]\nresolver = \"2\"\nmembers = [\"crates/fanalor-core\"]\n",
    );
    write(
        &folder.join("crates/fanalor-core/Cargo.toml"),
        "[package]\nname = \"fanalor-core\"\nversion = \"0.0.1\"\nedition = \"2021\"\n",
    );
    write(
        &folder.join("crates/fanalor-core/src/lib.rs"),
        "//! A toy engine.\n\n/// Its name.\npub fn engine() -> &'static str {\n    \"toy\"\n}\n",
    );
    git(folder, &["init", "--quiet"]);
    git(folder, &["add", "."]);
    git(folder, &["commit", "--quiet", "-m", "toy engine"]);
    git(folder, &["tag", TAG]);
    let path = folder.to_string_lossy().replace('\\', "/");
    if path.starts_with('/') {
        format!("file://{path}")
    } else {
        format!("file:///{path}")
    }
}

/// A project at `folder` on the toy engine at `url`: its game `game`, its
/// editor `<editor>`, whose binary prints `label`, its arguments and its
/// build folder, then ends.
pub fn toy_project(folder: &Path, url: &str, game: &str, editor: &str, label: &str) {
    write(
        &folder.join("Cargo.toml"),
        &format!(
            "[workspace]\nresolver = \"2\"\nmembers = [\"game\", \"editor\"]\n\n[workspace.dependencies]\nfanalor-core = {{ git = \"{url}\", tag = \"{TAG}\" }}\n"
        ),
    );
    write(
        &folder.join("game/Cargo.toml"),
        &format!("[package]\nname = \"{game}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nfanalor-core.workspace = true\n"),
    );
    write(
        &folder.join("game/src/lib.rs"),
        &format!(
            "//! A toy game.\n\n/// Which project this is.\npub const LABEL: &str = \"{label}\";\n"
        ),
    );
    write(
        &folder.join("game/build.ron"),
        &format!("(version: 1, name: \"{label}\", game: (package: \"{game}\"))"),
    );
    write(
        &folder.join("editor/Cargo.toml"),
        &format!("[package]\nname = \"{editor}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nfanalor-core.workspace = true\ngame = {{ path = \"../game\", package = \"{game}\" }}\n"),
    );
    write(
        &folder.join("editor/src/main.rs"),
        "fn main() {\n    let args: Vec<String> = std::env::args().skip(1).collect();\n    let build = std::env::var(\"CARGO_BUILD_BUILD_DIR\").unwrap_or_default();\n    println!(\"{} {} {:?} {}\", game::LABEL, fanalor_core::engine(), args, build);\n    println!(\"cargo {}\", std::env::var(\"CARGO\").unwrap_or_default());\n}\n",
    );
}

/// Builds the project at `folder` as the Hub does, waiting up to five
/// minutes; how the job ended.
pub fn build(folder: &Path, hub: &HubPaths) -> JobState {
    let layout = layout::read(folder).expect("a standalone project");
    let plan = BuildPlan::new(folder, &layout, hub);
    let cargo = cargo();
    let mut job = Job::spawn("build", folder, move |reporter| {
        build::run(reporter, &cargo, &plan).map(Finished::Editor)
    });
    let start = Instant::now();
    while !job.is_finished() {
        assert!(start.elapsed() < Duration::from_secs(300), "the build hung");
        job.poll();
        std::thread::sleep(Duration::from_millis(20));
    }
    job.state().clone()
}

/// The editor binary a successful build made.
pub fn editor_of(state: &JobState) -> PathBuf {
    match &state.outcome {
        Some(Ok(Finished::Editor(editor))) => editor.clone(),
        other => panic!("the build failed: {other:?}\n{}", state.output.join("\n")),
    }
}

/// What the toy editor at `editor` prints, run with no arguments.
pub fn says(editor: &Path) -> String {
    let out = Command::new(editor).output().expect("the editor runs");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}
