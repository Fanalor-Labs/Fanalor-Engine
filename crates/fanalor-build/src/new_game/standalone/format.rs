//! The Rust a standalone game is written with, formatted as `cargo fmt`
//! would: a template filled in with a long name (`the-incredibly-long-…`)
//! wants rewrapping, and the game's CI starts with `cargo fmt --check`.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The rustfmt to run: `RUSTFMT` when set, as cargo's `fmt` reads it,
/// otherwise the one on the path.
fn rustfmt() -> PathBuf {
    std::env::var_os("RUSTFMT").map_or_else(|| PathBuf::from("rustfmt"), PathBuf::from)
}

/// Formats `files` for `edition`, as `cargo fmt` would in their workspace
/// — the same rustfmt, finding the same `rustfmt.toml` above them, if any.
/// Best effort: the files are written either way, and a rustfmt that is
/// missing or fails is logged with what to run instead. Not `cargo fmt`
/// itself: it loads the workspace, and the engine's git tag may not be
/// fetched yet.
pub(super) fn files(files: &[PathBuf], edition: &str) {
    if files.is_empty() {
        return;
    }
    let outcome = Command::new(rustfmt())
        .args(["--edition", edition])
        .args(files)
        .output();
    match outcome {
        Ok(output) if output.status.success() => {}
        Ok(output) => log::warn!(
            "rustfmt did not format the new game ({}): {}; run `cargo fmt --all` in it",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ),
        Err(e) => log::warn!(
            "rustfmt could not run ({e}): the new game is written as its template has it; run `cargo fmt --all` in it"
        ),
    }
}

/// Whether `path` is a Rust source file.
pub(super) fn is_rust(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "rs")
}
