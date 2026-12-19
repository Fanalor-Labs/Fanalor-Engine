//! One file of a remote repository at a tag, read without cloning it: a
//! bare repository in a temporary folder fetches that tag alone, one
//! commit deep, and `git show` reads the file from it. GitHub serves no
//! `git archive --remote`; every git server serves a shallow fetch.

use std::path::Path;
use std::time::Duration;

use crate::process::{command, output_text, output_within};

/// How long the fetch may take: one commit of the engine, a few MB.
pub const FETCH_LIMIT: Duration = Duration::from_secs(120);

/// The text of `file` in the repository at `url` at tag `tag`, fetched
/// into a bare repository made in `scratch` (which must not exist) and
/// removed after, whatever happened.
pub fn file_at_tag(
    git: &Path,
    url: &str,
    tag: &str,
    file: &str,
    scratch: &Path,
) -> Result<String, String> {
    let read = read_into(git, url, tag, file, scratch);
    if let Err(e) = std::fs::remove_dir_all(scratch) {
        if e.kind() != std::io::ErrorKind::NotFound {
            log::warn!("cannot remove {}: {e}", scratch.display());
        }
    }
    read
}

fn read_into(
    git: &Path,
    url: &str,
    tag: &str,
    file: &str,
    scratch: &Path,
) -> Result<String, String> {
    if scratch.exists() {
        return Err(format!("{} is there already", scratch.display()));
    }
    let run = |args: &[&str], limit: Duration| {
        let mut git = command(git);
        git.args(args)
            .current_dir(scratch)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
        let output = output_within(git, limit)?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(format!("git {}: {}", args[0], output_text(&output)))
        }
    };
    std::fs::create_dir_all(scratch)
        .map_err(|e| format!("cannot create {}: {e}", scratch.display()))?;
    run(&["init", "--bare", "--quiet"], FETCH_LIMIT)?;
    run(
        &[
            "fetch",
            "--quiet",
            "--depth",
            "1",
            "--no-tags",
            url,
            "tag",
            tag,
        ],
        FETCH_LIMIT,
    )?;
    run(&["show", &format!("refs/tags/{tag}:{file}")], FETCH_LIMIT)
}

/// Whether `file`, relative to `folder`, is tracked by the repository
/// `folder` is in: what `git checkout` can bring back.
pub fn is_tracked(git: &Path, folder: &Path, file: &str) -> bool {
    command(git)
        .args(["ls-files", "--error-unmatch", "--", file])
        .current_dir(folder)
        .output()
        .is_ok_and(|output| output.status.success())
}
