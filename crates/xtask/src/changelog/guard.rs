//! `cargo xtask changelog guard BASE`: a pull request's changelog edits
//! are its own fragments, added. Against `BASE...HEAD` it fails on a
//! fragment modified or deleted, or any change outside `unreleased/` (a
//! release's file), unless a commit in `BASE..HEAD` carries a
//! `Changelog-Edit: <path> <why>` trailer naming that path or a folder
//! holding it. A release's pull request assembles the fragments and is
//! not guarded (CI skips `release/*` branches).

use std::path::Path;
use std::process::Command;

use super::layout::{DIR, UNRELEASED};

/// The trailer that allows a path: `Changelog-Edit: changelog/0.x/ split`.
pub const TRAILER: &str = "Changelog-Edit";

/// Checks the commits of `BASE..HEAD` in the repository at `root`.
pub fn run(root: &Path, base: &str) -> Result<(), String> {
    let diff = git(
        root,
        &[
            "diff",
            "--name-status",
            "--no-renames",
            &format!("{base}...HEAD"),
            "--",
            &format!("{DIR}/"),
        ],
    )?;
    let trailers = git(
        root,
        &[
            "log",
            &format!("--format=%(trailers:key={TRAILER},valueonly)"),
            &format!("{base}..HEAD"),
        ],
    )?;
    let found = violations(&diff, &allowed(&trailers));
    for violation in &found {
        println!("{violation}");
    }
    let changes = diff.lines().filter(|line| !line.trim().is_empty()).count();
    match found.len() {
        0 => {
            println!("changelog guard: {changes} changes under {DIR}/ since {base}, all allowed");
            Ok(())
        }
        n => Err(format!(
            "changelog guard: {n} of {changes} changes under {DIR}/ are not this pull \
             request's to make: add your own fragment under {UNRELEASED}/, or a \
             `{TRAILER}: <path> <why>` trailer to a commit"
        )),
    }
}

/// The paths the trailers allow, one per non-empty line: its first word.
fn allowed(trailers: &str) -> Vec<String> {
    trailers
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}

/// Each `--name-status` line not allowed: a fragment not added, or any
/// change outside `unreleased/`, its path not under an allowed one.
fn violations(name_status: &str, allowed: &[String]) -> Vec<String> {
    let fragments = format!("{UNRELEASED}/");
    name_status
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(status, path)| {
            let fine = if path.starts_with(&fragments) {
                *status == "A"
            } else {
                !path.starts_with(&format!("{DIR}/"))
            };
            !fine
                && !allowed.iter().any(|prefix| {
                    path == prefix || (prefix.ends_with('/') && path.starts_with(prefix.as_str()))
                })
        })
        .map(|(status, path)| match status {
            "A" => format!("{path}: added outside {fragments}: a release's file is the release's"),
            "D" => format!("{path}: deleted: only a release deletes fragments"),
            _ => format!("{path}: changed ({status}): edit only your own new fragment"),
        })
        .collect()
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIFF: &str = "\
A\tchangelog/unreleased/my-topic.md
M\tchangelog/unreleased/other.md
D\tchangelog/unreleased/gone.md
M\tchangelog/0.x/0.5/0.5.1.md
A\tchangelog/0.x/0.6/0.6.0.md
";

    #[test]
    fn only_an_added_fragment_passes() {
        let found = violations(DIFF, &[]);
        assert_eq!(found.len(), 4, "{found:#?}");
        assert!(found[0].starts_with("changelog/unreleased/other.md: changed (M)"));
        assert!(found[1].starts_with("changelog/unreleased/gone.md: deleted"));
        assert!(found[2].starts_with("changelog/0.x/0.5/0.5.1.md: changed"));
        assert!(found[3].starts_with("changelog/0.x/0.6/0.6.0.md: added outside"));
        assert!(violations("A\tchangelog/unreleased/a.md\n", &[]).is_empty());
    }

    #[test]
    fn a_trailer_allows_a_file_or_a_folder() {
        let allowed = allowed(
            "changelog/unreleased/other.md reworded for the split\n\nchangelog/0.x/ the split\n",
        );
        assert_eq!(allowed, ["changelog/unreleased/other.md", "changelog/0.x/"]);
        let found = violations(DIFF, &allowed);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].starts_with("changelog/unreleased/gone.md"));
        // A folder needs its slash: `changelog/0` allows nothing.
        assert_eq!(violations(DIFF, &["changelog/0".to_owned()]).len(), 4);
    }
}
