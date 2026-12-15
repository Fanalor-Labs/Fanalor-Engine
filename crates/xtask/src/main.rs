//! The repository's build tasks, run as `cargo xtask <task>`.
//!
//! The `xtask` convention: tasks are a binary in the workspace rather than a
//! shell script, so they are written in the language the project already
//! builds and run identically on every platform it does. `.cargo/config.toml`
//! holds the alias.

mod bench;
mod changelog;
mod conventions;
mod dist;
mod files;
mod guide;
mod migrate;
mod new_game;
mod pack;
mod pack_atlas;
mod packaging;
mod profile;
mod release_check;
mod server;
mod version;
mod web;
mod web_size;

use std::path::PathBuf;
use std::process::ExitCode;

use fanalor_player::{MANIFEST_FILE, PACK_FILE};

const USAGE: &str = "\
Usage: cargo xtask <TASK>

Tasks:
  dist [--web] [--manifest FILE] [--out DIR]
        Build the player with the `dist` profile (release, fat LTO, one
        codegen unit) and package it with its assets and manifest into
        DIR/<name> (default: build.ron, dist/). With --web,
        build it for the browser into DIR/<name>-web: the page, the wasm
        and the pack, for any static server. A game whose manifest names
        its server (`game: (package: …, server: BIN)`) ships it too, either
        way, natively into DIR/<name>-server with its assets
  pack [--manifest FILE] [--out FILE]
        Write the manifest and its assets as the one file a web build
        fetches (default: build.ron, dist/<name>-web/game.pak)
  new-game NAME [--title TITLE] [--3d]
        Make games/NAME: a game crate the editor loads and plays, with its
        build.ron, a first scene and a test that loads it as the editor
        does. With --3d, the first scene is 3D: a character walked where a
        following camera looks, mouse and stick look, a sun with shadows,
        a sky and crates. Only the defaults differ: either game can add
        scenes of the other dimension. Refuses, writing nothing, a NAME
        the workspace uses — a package, a library, a binary, a package in
        Cargo.lock, a dependency the template gives every game — and one
        cargo forbids a binary (deps, build, …) or Windows a folder (con,
        nul, …)
  pack-atlas FOLDER [--out FILE.atlas.ron] [--padding N] [--extrude N]
             [--trim] [--max-size N] [--root DIR]
        Pack every PNG under FOLDER into one sheet and the .atlas.ron
        that cuts it (default: FOLDER.atlas.ron and FOLDER.png beside
        it). Regions are named after the files and keep their index on
        a re-pack. Padding defaults to 2, extrusion to 1, the largest
        sheet to 4096; --trim cuts transparent borders off. --root is
        the asset root the texture hint is written against (default:
        assets/)
  migrate [FOLDER]... [--check]
        Rewrite every scene, prefab and clip under each FOLDER (default:
        the asset root of each build.ron in the workspace) as the engine
        reads and writes it: the current format, renamed components under
        their new names, as an editor save writes them (leading comments
        kept, any other dropped). With --check, write nothing, list what is
        out of date — an older version, or a file not as a save writes it —
        and fail if anything is
  guide
        Run the user guide's checked commands (docs/guide), in order, as
        someone following it from a clean checkout would
  bench [--save FILE] [--compare FILE]... [--threshold P]
        [--filter TEXT] [--runs N] [--quick]
        Build the benchmark suite (crates/fanalor-bench) with the bench
        profile (release, thin LTO, one codegen unit), run it and write
        its JSON to FILE (default: target/bench/latest.json).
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
        delete the fragments. Refuses, writing nothing, a version not
        X.Y.Z or not newer than the last release, a file that exists, no
        fragment, or a changelog `check` fails on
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
        Some("dist") => dist_command(args),
        Some("pack") => pack_command(args),
        Some("new-game") => new_game_command(args),
        Some("pack-atlas") => pack_atlas::run(args, &workspace_root()),
        Some("guide") => guide::run(&workspace_root()),
        Some("migrate") => migrate::run(args, &workspace_root()),
        Some("bench") => bench::run(args, &workspace_root()),
        Some("web-size") => web_size::run(args),
        Some("changelog") => changelog::run(args, &workspace_root()),
        Some("conventions") => conventions::run(args, &workspace_root()),
        Some("release-check") => release_check::run(args, &workspace_root()),
        Some("-h" | "--help") | None => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some(other) => Err(format!("unknown task `{other}`\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn dist_command(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let workspace = workspace_root();
    let mut manifest = workspace.join(MANIFEST_FILE);
    let mut out = workspace.join("dist");
    let mut for_web = false;
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("`{arg}` needs a value"));
        match arg.as_str() {
            "--manifest" => manifest = PathBuf::from(value()?),
            "--out" => out = PathBuf::from(value()?),
            "--web" => for_web = true,
            other => return Err(format!("unknown option `{other}`\n\n{USAGE}")),
        }
    }
    packaging::plan(&manifest, &out, for_web)?.run(&workspace)
}

fn new_game_command(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let mut name = None;
    let mut title = None;
    let mut dimension = new_game::Dimension::D2;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--title" => title = Some(args.next().ok_or("`--title` needs a value")?),
            "--3d" => dimension = new_game::Dimension::D3,
            other if other.starts_with("--") => {
                return Err(format!("unknown option `{other}`\n\n{USAGE}"))
            }
            other if name.is_none() => name = Some(other.to_owned()),
            other => return Err(format!("one name only, not `{other}` too")),
        }
    }
    let name = name.ok_or(format!("new-game needs a name\n\n{USAGE}"))?;
    let names = new_game::Names::new(&name, title.as_deref())?;
    let workspace = workspace_root();
    new_game::free_folder(&workspace, &names)?;
    // Read before anything is written: a name the workspace uses breaks it.
    let taken = new_game::Taken::read(&workspace)?;
    for warning in taken.warnings() {
        eprintln!("warning: {warning}");
    }
    let dir = new_game::create(&workspace, &names, dimension, &taken)?;
    // Best effort: a template filled in with a long name may want rewrapping.
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let _ = std::process::Command::new(cargo)
        .args(["fmt", "--package", &names.package])
        .current_dir(&dir)
        .status();
    println!("{}", new_game::next_steps(&names));
    Ok(())
}

fn pack_command(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let workspace = workspace_root();
    let mut manifest = workspace.join(MANIFEST_FILE);
    let mut out = None;
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("`{arg}` needs a value"));
        match arg.as_str() {
            "--manifest" => manifest = PathBuf::from(value()?),
            "--out" => out = Some(PathBuf::from(value()?)),
            other => return Err(format!("unknown option `{other}`\n\n{USAGE}")),
        }
    }
    let dist = workspace.join("dist");
    let plan = dist::plan(&manifest, &dist)?;
    let out = out.unwrap_or_else(|| {
        dist.join(format!("{}-web", plan.manifest.file_name()))
            .join(PACK_FILE)
    });
    pack::run(&plan, &out)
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
