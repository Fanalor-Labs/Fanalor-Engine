//! {{title}}'s build tasks, run as `cargo xtask <task>` (the alias in
//! `.cargo/config.toml`): the engine's game tasks — `dist`, `dist --web`,
//! `pack`, `pack-atlas`, `migrate` — on this workspace, whose build
//! manifest is `game/build.ron`.

use std::path::Path;
use std::process::ExitCode;

use fanalor_build::cli::Workspace;

fn main() -> ExitCode {
    // This crate is `xtask/`, at the workspace's root.
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = here.parent().unwrap_or(here);
    let workspace = Workspace::new(root).with_manifest(root.join("game").join("build.ron"));
    fanalor_build::cli::main(&workspace)
}
