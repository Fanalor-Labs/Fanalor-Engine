//! The game tasks as a command line: `cargo xtask <task>` in the engine's
//! repository and in a game's own, each binary handing over the tasks it
//! does not have itself.

mod android;
pub(crate) mod dist;
mod files;
pub(crate) mod migrate;
pub(crate) mod pack;
mod pack_atlas;
mod packaging;
mod profile;
mod server;
pub(crate) mod web;
mod workspace;

use std::path::PathBuf;
use std::process::ExitCode;

use fanalor_player::PACK_FILE;

use android::Machine;
use packaging::Platform;
pub use workspace::Workspace;

/// The game tasks' lines of a usage text, under its `Tasks:`.
pub const USAGE: &str =
    "  dist [--web | --android | --android-emulator] [--manifest FILE] [--out DIR]
        Build the player with the `dist` profile (release, fat LTO, one
        codegen unit) and package it with its assets and manifest into
        DIR/<name> (default: the workspace's build.ron, dist/). With --web,
        build it for the browser into DIR/<name>-web: the page, the wasm
        and the pack, for any static server. With --android, build the
        game's library for 64-bit phones and sign it into
        DIR/<name>-android/<name>.apk (docs/ANDROID.md); with
        --android-emulator, the same for the emulator on a PC (x86-64),
        as <name>-emulator.apk. A game whose
        manifest names its server (`game: (package: …, server: BIN)`)
        ships it too, whichever way, natively into DIR/<name>-server with its assets
  pack [--manifest FILE] [--out FILE]
        Write the manifest and its assets as the one file a web build
        fetches (default: the workspace's build.ron,
        dist/<name>-web/game.pak)
  pack-atlas FOLDER [--out FILE.atlas.ron] [--padding N] [--extrude N]
             [--trim] [--max-size N] [--root DIR]
        Pack every PNG under FOLDER into one sheet and the .atlas.ron
        that cuts it (default: FOLDER.atlas.ron and FOLDER.png beside
        it). Regions are named after the files and keep their index on
        a re-pack. Padding defaults to 2, extrusion to 1, the largest
        sheet to 4096; --trim cuts transparent borders off. --root is
        the asset root the texture hint is written against (default:
        the build manifest's)
  migrate [FOLDER]... [--check]
        Rewrite every scene, prefab and clip under each FOLDER (default:
        the asset root of each build.ron in the workspace — at its
        root, beside its build manifest, in games/*) as the engine
        reads and writes it: the current format, renamed components under
        their new names, as an editor save writes them (leading comments
        kept, any other dropped). With --check, write nothing, list what is
        out of date — an older version, or a file not as a save writes it —
        and fail if anything is";

/// A game repository's `cargo xtask`: the task this process's command line
/// names, run in `workspace`, its error printed; the usage for none,
/// `-h` or `--help`.
pub fn main(workspace: &Workspace) -> ExitCode {
    let mut args = std::env::args().skip(1);
    let usage = format!("Usage: cargo xtask <TASK>\n\nTasks:\n{USAGE}");
    let result = match args.next().as_deref() {
        Some("-h" | "--help") | None => {
            println!("{usage}");
            return ExitCode::SUCCESS;
        }
        Some(task) => run(task, args, workspace, &usage)
            .unwrap_or_else(|| Err(format!("unknown task `{task}`\n\n{usage}"))),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Runs the game task `task` with the arguments after it, in `workspace`;
/// `None` for a task that is not one of these. `usage` is the calling
/// command line's whole usage, which an unknown option's error ends with.
pub fn run(
    task: &str,
    args: impl Iterator<Item = String>,
    workspace: &Workspace,
    usage: &str,
) -> Option<Result<(), String>> {
    Some(match task {
        "dist" => dist_command(args, workspace, usage),
        "pack" => pack_command(args, workspace, usage),
        "pack-atlas" => pack_atlas::run(args, workspace, usage),
        "migrate" => migrate::run(args, workspace),
        _ => return None,
    })
}

fn dist_command(
    mut args: impl Iterator<Item = String>,
    workspace: &Workspace,
    usage: &str,
) -> Result<(), String> {
    let mut manifest = workspace.manifest().to_path_buf();
    let mut out = workspace.root().join("dist");
    let mut platform = Platform::Native;
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("`{arg}` needs a value"));
        match arg.as_str() {
            "--manifest" => manifest = PathBuf::from(value()?),
            "--out" => out = PathBuf::from(value()?),
            "--web" | "--android" | "--android-emulator" if platform != Platform::Native => {
                return Err(
                    "`--web`, `--android` and `--android-emulator` are a build each; run one, \
                     then the other"
                        .into(),
                )
            }
            "--web" => platform = Platform::Web,
            "--android" => platform = Platform::Android(Machine::Phone),
            "--android-emulator" => platform = Platform::Android(Machine::Emulator),
            other => return Err(format!("unknown option `{other}`\n\n{usage}")),
        }
    }
    packaging::plan(&manifest, &out, platform)?.run(workspace.root())
}

fn pack_command(
    mut args: impl Iterator<Item = String>,
    workspace: &Workspace,
    usage: &str,
) -> Result<(), String> {
    let mut manifest = workspace.manifest().to_path_buf();
    let mut out = None;
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("`{arg}` needs a value"));
        match arg.as_str() {
            "--manifest" => manifest = PathBuf::from(value()?),
            "--out" => out = Some(PathBuf::from(value()?)),
            other => return Err(format!("unknown option `{other}`\n\n{usage}")),
        }
    }
    let dist = workspace.root().join("dist");
    let plan = dist::plan(&manifest, &dist)?;
    let out = out.unwrap_or_else(|| {
        dist.join(format!("{}-web", plan.manifest.file_name()))
            .join(PACK_FILE)
    });
    pack::run(&plan, &out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_option_ends_with_the_caller_s_whole_usage() {
        let workspace = Workspace::new(std::env::temp_dir());
        for task in ["dist", "pack", "pack-atlas"] {
            let args = ["--no-such-option".to_owned()].into_iter();
            let error = run(task, args, &workspace, "THE WHOLE USAGE")
                .expect("a game task")
                .expect_err("unknown option");
            assert!(error.ends_with("THE WHOLE USAGE"), "{task}: {error}");
        }
        for both in [["--web", "--android"], ["--android", "--android-emulator"]] {
            let both = both.map(str::to_owned).into_iter();
            let error = run("dist", both, &workspace, "")
                .expect("a game task")
                .expect_err("one at a time");
            assert!(error.contains("a build each"), "{error}");
        }
        assert!(run("bench", std::iter::empty(), &workspace, "").is_none());
    }
}
