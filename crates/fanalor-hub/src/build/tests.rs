//! The build command and its progress, from cargo streams recorded on a
//! small workspace shaped as a project: an editor binary and a game
//! library sharing a dependency with a build script, and a dev-dependency
//! no build compiles (paths rewritten to `/work/my-game`).

use std::path::{Path, PathBuf};

use super::metadata::{from_json, host_triple};
use super::owners::Owners;
use super::*;
use crate::engine::EngineSource;

const BUILT: &str = include_str!("tests/built.jsonl");
const FRESH: &str = include_str!("tests/fresh.jsonl");
const FAILED: &str = include_str!("tests/failed.jsonl");
const METADATA: &str = include_str!("tests/metadata.json");

fn progress_of(stream: &str, total: usize) -> Progress {
    let mut progress = Progress::new(total);
    for line in stream.lines() {
        progress.feed(&parse_line(line).expect("a JSON line"));
    }
    progress
}

fn layout(engine: EngineSource) -> Layout {
    Layout {
        engine,
        name: "My Game".to_owned(),
        game_package: "my-game".to_owned(),
        editor_package: "my-game-editor".to_owned(),
        manifest: PathBuf::from("/work/my-game/game/build.ron"),
    }
}

fn tagged(tag: &str) -> EngineSource {
    EngineSource::Git {
        url: "https://e".to_owned(),
        tag: tag.to_owned(),
    }
}

#[test]
fn two_projects_on_1_version_share_its_build_folder_but_not_their_targets() {
    let hub = HubPaths::at("/data/fanalor");
    let a = BuildPlan::new(Path::new("/p/a"), &layout(tagged("v0.6.0")), &hub);
    let b = BuildPlan::new(Path::new("/p/b"), &layout(tagged("v0.6.0")), &hub);
    let other = BuildPlan::new(Path::new("/p/c"), &layout(tagged("v0.6.1")), &hub);
    assert_eq!(a.folders.build, Path::new("/data/fanalor/build/v0.6.0"));
    assert_eq!(a.folders.build, b.folders.build);
    assert_ne!(a.folders.build, other.folders.build);
    assert_eq!(a.folders.target, Path::new("/p/a/target"));
    assert_ne!(a.folders.target, b.folders.target);
    assert!(a.folders.shared);

    let env: Vec<(&str, &Path)> = a.folders.env().to_vec();
    assert_eq!(
        env,
        [
            ("CARGO_TARGET_DIR", Path::new("/p/a/target")),
            (
                "CARGO_BUILD_BUILD_DIR",
                Path::new("/data/fanalor/build/v0.6.0")
            ),
        ]
    );
}

#[test]
fn a_path_engine_builds_alone_in_its_1_target() {
    let hub = HubPaths::at("/data/fanalor");
    let plan = BuildPlan::new(
        Path::new("/p/a"),
        &layout(EngineSource::Path(PathBuf::from("/engine"))),
        &hub,
    );
    assert_eq!(plan.folders.build, Path::new("/p/a/target"));
    assert_eq!(plan.folders.target, plan.folders.build);
    assert!(!plan.folders.shared);
}

#[test]
fn the_command_builds_the_editor_and_the_game_together_as_json() {
    let hub = HubPaths::at("/data/fanalor");
    let plan = BuildPlan::new(Path::new("/p/a"), &layout(tagged("v0.6.0")), &hub);
    let packages = ["my-game-editor".to_owned(), "my-game".to_owned()];
    assert_eq!(
        plan.args(&packages),
        [
            "build",
            "--message-format",
            "json",
            "--color",
            "never",
            "--package",
            "my-game-editor",
            "--package",
            "my-game",
        ]
    );
    let command = plan.cargo(Path::new("cargo"), &plan.args(&packages));
    assert_eq!(command.get_current_dir(), Some(Path::new("/p/a")));
    let envs: Vec<_> = command.get_envs().collect();
    assert_eq!(envs.len(), 2);
}

#[test]
fn a_recorded_build_counts_3_crates_of_3_and_finds_the_editor() {
    let progress = progress_of(BUILT, 3);
    assert_eq!((progress.done(), progress.total()), (3, 3));
    assert_eq!(progress.finished(), Some(true));
    assert_eq!(progress.errors().len(), 0);
    assert_eq!(progress.warnings(), 1, "the game's unused variable");
    assert_eq!(
        progress.executable("my-game-editor"),
        Some(Path::new("/work/my-game/target/debug/my-game-editor"))
    );
}

#[test]
fn a_fresh_build_counts_its_3_crates_done_at_once() {
    let progress = progress_of(FRESH, 3);
    assert_eq!(progress.done(), 3);
    assert!(progress.executable("my-game-editor").is_some());
}

#[test]
fn a_failed_build_has_1_readable_error_and_launches_no_editor_it_linked() {
    let progress = progress_of(FAILED, 3);
    assert_eq!(progress.finished(), Some(false));
    assert_eq!(progress.errors().len(), 1);
    let error = &progress.errors()[0];
    assert!(
        error.starts_with("error[E0308]: mismatched types"),
        "{error}"
    );
    assert!(error.contains("game/src/lib.rs:1"), "{error}");
    assert_eq!(progress.done(), 2, "dep and the editor, not the game");
    // The editor linked before the game failed: its binary is on disk, and
    // still not handed on, since the game it would load is not this build's.
    assert!(progress.executable("my-game-editor").is_some());
    let failed = Err("cargo failed (exit status: 101)".to_owned());
    let refused = run::outcome(failed, &progress, "my-game-editor").expect_err("no editor");
    assert!(
        refused.starts_with("the build failed with 1 error"),
        "{refused}"
    );

    let built = progress_of(BUILT, 3);
    assert_eq!(
        run::outcome(Ok(()), &built, "my-game-editor"),
        Ok(PathBuf::from("/work/my-game/target/debug/my-game-editor"))
    );
    assert!(run::outcome(Ok(()), &built, "another-editor").is_err());
}

#[test]
fn a_total_too_small_grows_to_what_was_done() {
    assert_eq!(progress_of(BUILT, 1).total(), 3);
}

#[test]
fn metadata_counts_3_crates_to_build_and_4_local_packages_leaving_the_dev_dependency_out() {
    let json: serde_json::Value = serde_json::from_str(METADATA).expect("json");
    let metadata = from_json(&json, "my-game", "my-game-editor").expect("reads");
    assert_eq!(metadata.total, 3);
    // This editor takes no `fanalor-editor`: built because it is launched.
    assert_eq!(metadata.packages, ["my-game", "my-game-editor"]);
    assert!(metadata.editor_apart);
    assert_eq!(
        metadata.local_names(),
        ["dep", "devonly", "my-game", "my-game-editor"]
    );
    assert_eq!(metadata.spec("my-game"), "my-game@0.1.0");
    assert_eq!(
        metadata.local_name("path+file:///work/my-game/game#my-game@0.1.0"),
        Some("my-game")
    );
    assert!(from_json(&json, "not-a-member", "my-game-editor").is_err());
}

#[test]
fn a_184_project_builds_its_game_and_1_editor_as_its_hot_reload_does_not_its_mcp_or_xtask() {
    let member = |name: &str, folder: &str, deps: serde_json::Value| {
        serde_json::json!({
            "name": name, "version": "0.1.0", "source": null,
            "id": format!("path+file:///w/{folder}#{name}@0.1.0"),
            "dependencies": deps,
        })
    };
    let dep = |name: &str, kind: Option<&str>| serde_json::json!({"name": name, "kind": kind});
    let members = [
        member(
            "my-game",
            "game",
            serde_json::json!([dep("fanalor-core", None)]),
        ),
        member(
            "my-game-editor",
            "editor",
            serde_json::json!([
                dep("fanalor-editor", None),
                dep("fanalor-bridge", Some("dev"))
            ]),
        ),
        member(
            "my-game-xtask",
            "xtask",
            serde_json::json!([dep("fanalor-build", None)]),
        ),
        member(
            "my-game-mcp",
            "mcp",
            serde_json::json!([dep("fanalor-mcp", None), dep("fanalor-editor", Some("dev"))]),
        ),
    ];
    let engine_editor = serde_json::json!({
        "name": "fanalor-editor", "version": "0.6.0",
        "source": "git+https://e?tag=v0.6.0#abc",
        "id": "git+https://e?tag=v0.6.0#fanalor-editor@0.6.0",
        "dependencies": [],
    });
    let ids: Vec<String> = members
        .iter()
        .map(|m| m["id"].as_str().expect("id").to_owned())
        .collect();
    let mut packages = members.to_vec();
    packages.push(engine_editor);
    let nodes: Vec<_> = packages
        .iter()
        .map(|p| serde_json::json!({"id": p["id"], "deps": []}))
        .collect();
    let json = serde_json::json!({
        "packages": packages,
        "workspace_members": ids,
        "resolve": {"nodes": nodes},
    });
    let metadata = from_json(&json, "my-game", "my-game-editor").expect("reads");
    assert_eq!(metadata.packages, ["my-game", "my-game-editor"]);
    assert!(!metadata.editor_apart);
    assert_eq!(metadata.total, 2);
}

#[test]
fn the_host_is_read_from_cargos_5th_line() {
    let version = "cargo 1.100.0 (3acc79c0c 2026-11-05)\nrelease: 1.100.0\ncommit-hash: 3acc\ncommit-date: 2026-11-05\nhost: x86_64-unknown-linux-gnu\nlibgit2: 1.9.1\n";
    assert_eq!(
        host_triple(version).as_deref(),
        Some("x86_64-unknown-linux-gnu")
    );
    assert_eq!(host_triple("cargo 1.0"), None);
}

/// A unit of `name` in `build` as cargo 1.91 lays it out, its fingerprint
/// written now.
fn unit(build: &Path, name: &str, hash: &str, text: &str) {
    let folder = build
        .join("debug/build")
        .join(name)
        .join(hash)
        .join("fingerprint");
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::write(folder.join(format!("lib-{name}")), text).expect("write");
}

fn later() -> std::time::SystemTime {
    std::time::SystemTime::now() + std::time::Duration::from_secs(60)
}

#[test]
fn a_package_another_project_built_is_cleaned_once_then_owned() {
    let dir = fanalor_testkit::Scratch::new("hub-owners");
    let build = dir.join("build");
    let names = ["my-game-editor".to_owned(), "xtask".to_owned()];
    let (a, b) = (dir.join("a"), dir.join("b"));

    // A folder never built in hands nothing over.
    assert!(Owners::load(&build).foreign(&names, &a).is_empty());
    unit(&build, "my-game-editor", "1111", "a's editor");
    unit(&build, "xtask", "2222", "a's xtask");
    let mut owners = Owners::load(&build);
    owners.claim(&names, &a, later());
    owners.save().expect("saved");

    let owners = Owners::load(&build);
    assert!(owners.foreign(&names, &a).is_empty());
    assert_eq!(owners.foreign(&names, &b), names);

    // b builds its xtask over a's and claims it.
    unit(&build, "xtask", "2222", "b's xtask, longer");
    let mut owners = Owners::load(&build);
    owners.claim(&names[1..], &b, later());
    owners.save().expect("saved");
    assert_eq!(Owners::load(&build).foreign(&names, &a), ["xtask"]);
}

#[test]
fn a_build_the_hub_never_saw_makes_1_package_foreign_even_to_its_owner() {
    let dir = fanalor_testkit::Scratch::new("hub-owners-unseen");
    let build = dir.join("build");
    let names = ["editor".to_owned(), "game".to_owned()];
    let (a, b) = (dir.join("a"), dir.join("b"));
    unit(&build, "editor", "1111", "b's editor");
    unit(&build, "game", "2222", "b's game");
    let mut owners = Owners::load(&build);
    owners.claim(&names, &b, later());
    owners.save().expect("saved");

    // a's editor, open on a, rebuilds `editor` through its MCP tools; the
    // record still says b.
    unit(&build, "editor", "1111", "a's editor, rebuilt by hand");
    let owners = Owners::load(&build);
    assert_eq!(owners.foreign(&names, &b), ["editor"]);
    assert_eq!(
        owners.foreign(&names, &a),
        names,
        "a never had them recorded"
    );
}

#[test]
fn a_file_written_after_the_build_ended_is_not_claimed_and_stays_foreign() {
    let dir = fanalor_testkit::Scratch::new("hub-owners-after");
    let build = dir.join("build");
    let names = ["game".to_owned()];
    let a = dir.join("a");
    let before = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    unit(&build, "game", "2222", "written by a later build");
    let mut owners = Owners::load(&build);
    owners.claim(&names, &a, before);
    owners.save().expect("saved");
    assert_eq!(Owners::load(&build).foreign(&names, &a), names);
}

#[test]
fn a_build_folder_with_no_record_hands_over_all_2_packages_and_their_old_layout() {
    let dir = fanalor_testkit::Scratch::new("hub-owners-unknown");
    let build = dir.join("build");
    unit(&build, "editor", "1111", "someone's");
    // The layout before cargo 1.91: `.fingerprint/<name>-<hash>`.
    let old = build.join("debug/.fingerprint/game-0123456789abcdef");
    std::fs::create_dir_all(&old).expect("folder");
    std::fs::write(old.join("lib-game"), "someone's").expect("write");
    // `game-editor-<hash>` is no unit of `game`.
    let other = build.join("debug/.fingerprint/game-editor-0123456789abcdef");
    std::fs::create_dir_all(&other).expect("folder");
    std::fs::write(other.join("bin-game-editor"), "x").expect("write");
    assert_eq!(super::owners::units(&build, "game").len(), 1);
    let names = ["editor".to_owned(), "game".to_owned()];
    assert_eq!(Owners::load(&build).foreign(&names, &dir.join("a")), names);
}

#[test]
fn a_finished_build_s_total_is_the_3_it_compiled_not_the_5_estimated() {
    let progress = progress_of(BUILT, 5);
    assert_eq!(progress.finished(), Some(true));
    assert_eq!((progress.done(), progress.total()), (3, 3));
    let mut running = Progress::new(5);
    running.feed(&parse_line(BUILT.lines().next().expect("a line")).expect("json"));
    assert_eq!(running.total(), 5, "the estimate while it runs");
    assert_eq!(progress_of(FRESH, 3).fresh().count(), 3);
    assert_eq!(progress_of(BUILT, 3).fresh().count(), 0);
}
