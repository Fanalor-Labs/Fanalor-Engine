//! The game tasks as a command line: `cargo xtask <task>` in the engine's
//! repository and in a game's own, each binary handing over the tasks it
//! does not have itself.

pub(crate) mod dist;
mod files;
pub(crate) mod migrate;
pub(crate) mod pack;
mod pack_atlas;
mod packaging;
mod profile;
mod server;
pub(crate) mod web;

use std::path::{Path, PathBuf};

use fanalor_player::{MANIFEST_FILE, PACK_FILE};

/// The game tasks' lines of a usage text, under its `Tasks:`.
pub const USAGE: &str = "  dist [--web] [--manifest FILE] [--out DIR]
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
        and fail if anything is";

/// Runs the game task `task` with the arguments after it, in the
/// workspace at `workspace`; `None` for a task that is not one of these.
pub fn run(
    task: &str,
    args: impl Iterator<Item = String>,
    workspace: &Path,
) -> Option<Result<(), String>> {
    Some(match task {
        "dist" => dist_command(args, workspace),
        "pack" => pack_command(args, workspace),
        "pack-atlas" => pack_atlas::run(args, workspace),
        "migrate" => migrate::run(args, workspace),
        _ => return None,
    })
}

fn dist_command(mut args: impl Iterator<Item = String>, workspace: &Path) -> Result<(), String> {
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
    packaging::plan(&manifest, &out, for_web)?.run(workspace)
}

fn pack_command(mut args: impl Iterator<Item = String>, workspace: &Path) -> Result<(), String> {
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
