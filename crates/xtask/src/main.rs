//! The repository's build tasks, run as `cargo xtask <task>`.
//!
//! The `xtask` convention: tasks are a binary in the workspace rather than a
//! shell script, so they are written in the language the project already
//! builds and run identically on every platform it does. `.cargo/config.toml`
//! holds the alias.

mod bench;
mod changelog;
mod conventions;
mod guide;
mod release_check;
mod version;
mod web_size;

use std::path::PathBuf;
use std::process::ExitCode;

use fanalor_build::cli::Workspace;
use fanalor_build::new_game::{self, standalone};

/// The engine repository's own tasks' lines of the usage, after the game
/// tasks' ([`fanalor_build::cli::USAGE`]).
const ENGINE_TASKS: &str = "\
  new-game NAME [--title TITLE] [--3d] [--standalone DIR [--engine-path ENGINE]]
        Make games/NAME: a game crate the editor loads and plays, with its
        build.ron, a first scene and a test that loads it as the editor
        does. With --3d, the first scene is 3D: a character walked where a
        following camera looks, mouse and stick look, a sun with shadows,
        a sky and crates. Only the defaults differ: either game can add
        scenes of the other dimension. Refuses, writing nothing, a NAME
        the workspace uses — a package, a library, a binary, a package in
        Cargo.lock, a dependency the template gives every game — and one
        cargo forbids a binary (deps, build, …) or Windows a folder (con,
        nul, …). With --standalone, make DIR instead: a workspace of its
        own for a game in a repository of its own — game/, the editor
        built beside it, its xtask and MCP server, a README, CLAUDE.md and
        CI — taking the engine by this release's git tag (v<version>), or
        with --engine-path by the path of the engine's checkout ENGINE.
        Refuses, writing nothing, an ENGINE of a version that may not read
        what it writes, and the tag while this checkout is on its way to a
        release that is not out
  guide
        Run the user guide's checked commands (docs/guide), in order, as
        someone following it from a clean checkout would
  bench [--save FILE] [--compare FILE]... [--threshold P]
        [--filter TEXT] [--runs N] [--quick]
        Build the benchmark suite (crates/fanalor-bench) with the bench
        profile (release, thin LTO, one codegen unit) and the flags in
        crates/fanalor-bench/rustflags.txt added to RUSTFLAGS (every
        function on 64 bytes), run it and write its JSON to FILE
        (default: target/bench/latest.json). Setting RUSTFLAGS makes
        cargo ignore a cargo config's rustflags (put those in RUSTFLAGS,
        which is kept), and the first run rebuilds every dependency.
        With --compare, compare it with an earlier run (several files:
        the best of them) and fail if a benchmark slowed past its
        threshold, or past P percent for all of them. --runs keeps the
        best of N runs; --quick only checks that the suite runs
  changelog check
        Check every fragment under changelog/unreleased/ (only ### Added,
        Changed, Deprecated, Removed, Fixed or Security sections of `- `
        entries, at least one, a Breaking entry under Changed, no ## or
        version heading), every release file under
        changelog/<major>.x/<major>.<minor>/ (its heading, date and
        introduction) and that CHANGELOG.md lists every release file and
        only those, newest first. CI runs it on every pull request
  changelog release X.Y.Z [--date YYYY-MM-DD]
        Assemble the fragments into
        changelog/<major>.x/<major>.<minor>/X.Y.Z.md: section by section
        in Keep a Changelog's order, entries by fragment name, under its
        heading (default date: today, UTC) and a `TODO: intro` for a
        person to replace. Add its line and links to CHANGELOG.md and
        delete the fragments. X.Y.Z is the next patch of a minor already
        released, the newest or an older one (support/X.Y), or the next
        minor or major. Refuses, writing nothing, any other version, a
        file that exists, no fragment, or a changelog `check` fails on
  changelog guard BASE
        Fail if, since BASE (origin/main), a fragment was modified or
        deleted or anything under changelog/ outside unreleased/ changed,
        unless a commit since BASE has a `Changelog-Edit: <path> <why>`
        trailer naming that path or its folder (`changelog/0.x/`). CI runs
        it on pull requests from branches other than release/*
  conventions
        Check every member under crates/ and games/ against the
        mechanical rules of docs/CONVENTIONS.md: no unwrap outside tests,
        no print in a library, no version in a member's Cargo.toml, a
        package named as its folder, no mod.rs but tests/<dir>/mod.rs, no
        module past 400 lines of code, a comment on every #[allow], a //!
        header on every crate root, #![warn(missing_docs)] in every
        library, no function in an engine crate's lib.rs, no -rs or rust-
        in a package's name. Each violation as
        path:line: rule: message; fails if any. CI and release-check run
        it
  release-check [--version X.Y.Z] [--offline]
        Check everything mechanical a release must have done (default:
        the workspace's version): the version and the lockfile; the
        engine new projects are made for; the
        release's changelog file (its dated heading, an introduction that
        is not TODO, the Breaking notice), its line and links in
        CHANGELOG.md, no fragment left in changelog/unreleased/; every
        spot that names the current release (site footers, the README's
        status, …); no older version left on the site outside its history
        pages and allowed places; the site's languages and check.py;
        STATUS.md, the spec and plans, the stage rows' decisions, the
        decisions' index; the code against docs/CONVENTIONS.md (cargo
        xtask conventions); and no tag on origin yet (--offline: the local
        tags). Each item pass or FAIL with its file:line; fails if any
        failed. The rules are data in docs/release-check.ron;
        docs/RELEASE.md and the release checklist issue say the rest
  web-size --budget FILE WASM
        Gzip WASM at level 9 and fail if it is larger than the number of
        bytes FILE holds, naming both. CI holds the sandbox player's
        release wasm to crates/fanalor-player/web/size-budget.txt
        (docs/WEB.md, \"The size budget\")";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let result = match args.next().as_deref() {
        Some("new-game") => new_game_command(args),
        Some("guide") => guide::run(&workspace_root()),
        Some("bench") => bench::run(args, &workspace_root()),
        Some("web-size") => web_size::run(args),
        Some("changelog") => changelog::run(args, &workspace_root()),
        Some("conventions") => conventions::run(args, &workspace_root()),
        Some("release-check") => release_check::run(args, &workspace_root()),
        Some("-h" | "--help") | None => {
            println!("{}", usage());
            return ExitCode::SUCCESS;
        }
        Some(other) => {
            fanalor_build::cli::run(other, args, &Workspace::new(workspace_root()), &usage())
                .unwrap_or_else(|| Err(format!("unknown task `{other}`\n\n{}", usage())))
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn new_game_command(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let mut name = None;
    let mut title = None;
    let mut dimension = new_game::Dimension::D2;
    let mut standalone = None;
    let mut engine_path = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--title" => title = Some(args.next().ok_or("`--title` needs a value")?),
            "--3d" => dimension = new_game::Dimension::D3,
            "--standalone" => {
                standalone = Some(PathBuf::from(
                    args.next().ok_or("`--standalone` needs a folder")?,
                ))
            }
            "--engine-path" => {
                engine_path = Some(PathBuf::from(
                    args.next()
                        .ok_or("`--engine-path` needs the engine's folder")?,
                ))
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown option `{other}`\n\n{}", usage()))
            }
            other if name.is_none() => name = Some(other.to_owned()),
            other => return Err(format!("one name only, not `{other}` too")),
        }
    }
    let name = name.ok_or(format!("new-game needs a name\n\n{}", usage()))?;
    let names = new_game::Names::new(&name, title.as_deref())?;
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    if let Some(dir) = standalone {
        // Not inside this repository, whichever engine it takes: under
        // games/* it would be this workspace's member.
        standalone::outside(&dir, &workspace_root())?;
        // `create` makes the path absolute (never `\\?\`-prefixed, as
        // `canonicalize` makes one on Windows), and formats what it writes.
        let engine = match engine_path {
            Some(path) => standalone::Engine::Path(path),
            None => standalone::Engine::released()?,
        };
        let dir = standalone::create(&dir, &names, dimension, &engine)?;
        println!("{}", standalone::next_steps(&dir, &names));
        return Ok(());
    }
    if engine_path.is_some() {
        return Err("`--engine-path` is for a `--standalone` game: a game in this workspace takes the engine from it".into());
    }
    let workspace = workspace_root();
    new_game::free_folder(&workspace, &names)?;
    // Read before anything is written: a name the workspace uses breaks it.
    let taken = new_game::Taken::read(&workspace)?;
    for warning in taken.warnings() {
        eprintln!("warning: {warning}");
    }
    let dir = new_game::create(&workspace, &names, dimension, &taken)?;
    // Best effort: a template filled in with a long name may want rewrapping.
    let _ = std::process::Command::new(cargo)
        .args(["fmt", "--package", &names.package])
        .current_dir(&dir)
        .status();
    println!("{}", new_game::next_steps(&names));
    Ok(())
}

/// The whole usage: the game tasks, then the repository's own.
fn usage() -> String {
    format!(
        "Usage: cargo xtask <TASK>\n\nTasks:\n{}\n{ENGINE_TASKS}",
        fanalor_build::cli::USAGE
    )
}

/// The workspace root: two levels above this crate's manifest. Not the
/// working directory, which is wherever `cargo xtask` was typed.
fn workspace_root() -> PathBuf {
    let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    crate_dir
        .parent()
        .and_then(|crates| crates.parent())
        .map(PathBuf::from)
        .unwrap_or(crate_dir)
}
