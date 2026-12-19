//! What the Hub asks git: whether a project has uncommitted changes, and
//! which versions the engine's repository has tagged.
//!
//! Through the `git` program, as cargo's `git-fetch-with-cli` does: its
//! credentials and proxy settings are the user's own, and the Hub needs no
//! HTTP client.

mod tags;

use std::path::{Path, PathBuf};

pub use tags::{parse_ls_remote, Version};

use crate::process::{command, output_text};

/// The `git` program: on `PATH`.
pub const GIT: &str = "git";

/// Whether `folder` is inside a git work tree: a `.git` (a folder, or a
/// worktree's file) in it or in a folder above it.
pub fn repository_of(folder: &Path) -> Option<PathBuf> {
    folder
        .ancestors()
        .find(|dir| dir.join(".git").exists())
        .map(Path::to_path_buf)
}

/// Why a project may not be changed now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unclean {
    /// Tracked files have uncommitted changes, listed as `git status
    /// --short` lists them.
    Changes(Vec<String>),
    /// It is a repository, but `git` could not say.
    Unknown(String),
}

impl std::fmt::Display for Unclean {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Changes(lines) => write!(
                f,
                "it has uncommitted changes; commit or stash them first, so the upgrade can be undone:\n{}",
                lines.join("\n")
            ),
            Self::Unknown(why) => write!(
                f,
                "it is a git repository, but whether it has uncommitted changes is unknown: {why}"
            ),
        }
    }
}

/// `Ok` when `folder` may be changed: it is in no repository, or its
/// tracked files are as committed. Untracked files are not counted:
/// nothing the Hub does changes them, and `git checkout -- .` would not
/// bring them back either.
pub fn check_clean(git: &Path, folder: &Path) -> Result<(), Unclean> {
    if repository_of(folder).is_none() {
        return Ok(());
    }
    let output = command(git)
        .args(["status", "--porcelain", "--untracked-files=no"])
        .current_dir(folder)
        .output()
        .map_err(|e| Unclean::Unknown(format!("cannot run git: {e}")))?;
    if !output.status.success() {
        return Err(Unclean::Unknown(output_text(&output)));
    }
    let changes: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect();
    if changes.is_empty() {
        Ok(())
    } else {
        Err(Unclean::Changes(changes))
    }
}

/// The release versions the repository at `url` has tagged, newest first,
/// from `git ls-remote --tags`; the error is git's own words.
pub fn remote_versions(git: &Path, url: &str) -> Result<Vec<Version>, String> {
    let output = command(git)
        .args(["ls-remote", "--tags", "--refs", url])
        // A private repository with no credentials stored would otherwise
        // wait for a password on a terminal the Hub does not have.
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !output.status.success() {
        return Err(output_text(&output));
    }
    Ok(parse_ls_remote(&String::from_utf8_lossy(&output.stdout)))
}

#[cfg(test)]
mod tests;
