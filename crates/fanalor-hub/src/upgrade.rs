//! Moving a project to another engine version: every `fanalor-*` tag
//! rewritten, the engine's `Cargo.lock` for it taken ([`relock`]), the
//! project's own `cargo xtask migrate`, and a build — what stage 184's
//! decision says an upgrade is.
//!
//! It must always be possible to go back. In git, an upgrade is refused
//! on uncommitted changes, and `git checkout` undoes it. Outside git — the
//! user confirmed it first — what it changes is copied into a dated folder
//! in the project before it is changed ([`backup`]). A failure says how to
//! undo what was done up to the step that failed.

pub mod backup;
pub mod relock;

use std::path::{Path, PathBuf};

use crate::build::{self, BuildPlan};
use crate::engine;
use crate::git;
use crate::jobs::Reporter;
use crate::paths::HubPaths;
use crate::projects::{layout, now};
use crate::toolchain::Toolchain;
use backup::Backup;
use relock::{relock, Relock};

/// One upgrade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upgrade {
    /// The project's root.
    pub project: PathBuf,
    /// The tag it moves to.
    pub tag: String,
}

/// How far an upgrade got before it failed: what there is to undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reached {
    /// Nothing was changed.
    #[default]
    Nothing,
    /// `Cargo.toml` and `Cargo.lock` were.
    Manifests,
    /// The assets `migrate` rewrote too, and the build began.
    Everything,
}

/// Rewrites the root manifest of the project in `folder` to `tag`; the tag
/// it was at.
pub fn rewrite(folder: &Path, tag: &str) -> Result<String, String> {
    let path = engine::manifest_path(folder);
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let was = engine::read_manifest(&text, folder).map_err(|e| e.to_string())?;
    let moved = engine::retag(&text, tag).map_err(|e| e.to_string())?;
    std::fs::write(&path, moved).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(was.label().to_owned())
}

/// How to undo an upgrade that got to `reached`: with git when the project
/// is in a repository — `Cargo.lock` with it only when `lock_in_git`, else
/// from `backup` — and from `backup` alone when it is in none.
pub fn rollback_hint(
    folder: &Path,
    reached: Reached,
    backup: Option<&Path>,
    lock_in_git: bool,
) -> String {
    let in_git = git::repository_of(folder).is_some();
    let lock = match (lock_in_git, backup) {
        (true, _) => String::new(),
        (false, Some(backup)) => format!(
            " Cargo.lock is not in git: copy it back from {}.",
            backup.display()
        ),
        (false, None) => " Cargo.lock is not in git and was not backed up.".to_owned(),
    };
    match (reached, in_git, backup) {
        (Reached::Nothing, _, _) => "Nothing was changed.".to_owned(),
        (Reached::Manifests, true, _) if lock_in_git => {
            "To go back, run `git checkout -- Cargo.toml Cargo.lock` in the project's folder."
                .to_owned()
        }
        (Reached::Manifests, true, _) => {
            format!("To go back, run `git checkout -- Cargo.toml` in the project's folder.{lock}")
        }
        (Reached::Everything, true, _) => {
            format!("To go back, run `git checkout -- .` in the project's folder.{lock}")
        }
        (Reached::Manifests, false, Some(backup)) => format!(
            "To go back, copy Cargo.toml and Cargo.lock from {} back into the project's folder.",
            backup.display()
        ),
        (Reached::Everything, false, Some(backup)) => format!(
            "To go back, copy everything in {} back into the project's folder: each file is in its place.",
            backup.display()
        ),
        (_, false, None) => "It was not backed up: undo it by hand.".to_owned(),
    }
}

/// How to go on after a failure, as a line before the one that undoes: empty
/// unless `only_the_build` failed, at what the release broke. Then the
/// project is on `tag` with its files migrated, and its code is what is left.
fn go_on_hint(tag: &str, only_the_build: bool) -> String {
    if !only_the_build {
        return String::new();
    }
    format!(
        "To stay on {tag}, change what the errors name (\"Migrating from\" in the \
         release's notes says how) and press Open, which builds again.\n"
    )
}

/// What an upgrade has done so far: what there is to undo, and how.
#[derive(Debug, Default)]
struct Done {
    reached: Reached,
    /// Whether the migration ended well, so only the build was left.
    migrated: bool,
    backup: Option<Backup>,
    /// Whether git can bring `Cargo.lock` back.
    lock_in_git: bool,
}

impl Upgrade {
    /// Runs it, reporting through `reporter`: the editor's binary its
    /// build made. A failure ends with how to undo what was done, after how
    /// to go on when only the build was left.
    pub fn run(
        &self,
        reporter: &Reporter,
        toolchain: &Toolchain,
        git_program: &Path,
        paths: &HubPaths,
    ) -> Result<PathBuf, String> {
        let mut done = Done::default();
        let upgraded = self.steps(reporter, toolchain, git_program, paths, &mut done);
        upgraded.map_err(|e| {
            let hint = rollback_hint(
                &self.project,
                done.reached,
                done.backup.as_ref().map(Backup::folder),
                done.lock_in_git,
            );
            let only_the_build = done.migrated && !reporter.is_cancelled();
            format!("{e}\n\n{}{hint}", go_on_hint(&self.tag, only_the_build))
        })
    }

    fn steps(
        &self,
        reporter: &Reporter,
        toolchain: &Toolchain,
        git_program: &Path,
        paths: &HubPaths,
        done: &mut Done,
    ) -> Result<PathBuf, String> {
        let in_git = git::repository_of(&self.project).is_some();
        if in_git {
            reporter.step("Checking for uncommitted changes");
            git::check_clean(git_program, &self.project)
                .map_err(|e| format!("Not upgraded: {e}"))?;
        }
        done.lock_in_git = in_git && git::is_tracked(git_program, &self.project, LOCK);
        done.backup = self.back_up(in_git, done.lock_in_git)?;
        if let Some(backup) = &done.backup {
            reporter.step(format!("Backed up into {}", backup.folder().display()));
        }
        reporter.step(format!("Moving the engine to {}", self.tag));
        rewrite(&self.project, &self.tag)?;
        done.reached = Reached::Manifests;

        let layout = layout::read(&self.project).map_err(|e| e.to_string())?;
        let engine::EngineSource::Git { url, .. } = &layout.engine else {
            return Err("its engine is a path, which has no tag to move".to_owned());
        };
        reporter.step(format!("Taking the engine's Cargo.lock of {}", self.tag));
        let scratch = paths
            .cache()
            .join("fetch")
            .join(format!("{}-{}", std::process::id(), now()));
        match relock(&self.project, url, &self.tag, git_program, &scratch)? {
            Relock::Carried => {
                reporter.line("The lock this Hub carries for it, its own release's.")
            }
            Relock::Fetched => reporter.line("Its lock, read from the engine's repository."),
            Relock::Left(why) => {
                log::warn!("{}: {why}", self.project.display());
                reporter.line(&why);
            }
        }
        let plan = BuildPlan::new(&self.project, &layout, paths);
        let cargo = &toolchain.cargo;
        // The xtask that migrates is the project's own, compiled into the
        // new version's folder once it is handed back.
        let (backup, reached, migrated) = (&done.backup, &mut done.reached, &mut done.migrated);
        build::run_with(reporter, cargo, &plan, |_| {
            if let Some(backup) = backup.as_ref().filter(|_| !in_git) {
                reporter.step("Backing up the files the migration changes");
                for file in outdated(reporter, cargo, &plan)? {
                    backup.keep(&file)?;
                }
            }
            *reached = Reached::Everything;
            reporter.step("cargo xtask migrate");
            let migrate = ["xtask", "migrate"].map(str::to_owned);
            reporter.run(plan.cargo(cargo, &migrate), |l| reporter.line(l))?;
            *migrated = true;
            Ok(())
        })
    }

    /// Copies into a backup what git cannot bring back: `Cargo.toml` and
    /// `Cargo.lock` of a project in no repository (the migrated files are
    /// added before migrating), or an untracked — or ignored —
    /// `Cargo.lock` of one in a repository, which the upgrade rewrites.
    fn back_up(&self, in_git: bool, lock_in_git: bool) -> Result<Option<Backup>, String> {
        let files: &[&str] = match (in_git, lock_in_git) {
            (false, _) => &["Cargo.toml", LOCK],
            (true, false) if self.project.join(LOCK).is_file() => &[LOCK],
            (true, _) => return Ok(None),
        };
        let was = engine::read(&self.project).map_err(|e| e.to_string())?;
        let kept = Backup::start(&self.project, was.label(), now())?;
        for file in files {
            kept.keep(Path::new(file))?;
        }
        Ok(Some(kept))
    }
}

/// The lockfile, at the project's root.
const LOCK: &str = "Cargo.lock";

/// The files `cargo xtask migrate` would rewrite, from its `--check`
/// (`out of date: <path> (<kind>)` lines, paths from the project's root).
/// The check fails when there are some, which is no error here.
fn outdated(reporter: &Reporter, cargo: &Path, plan: &BuildPlan) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    let check = ["xtask", "migrate", "--check"].map(str::to_owned);
    let listed = reporter.run(plan.cargo(cargo, &check), |line| {
        reporter.line(line);
        if let Some(file) = outdated_file(line) {
            files.push(file);
        }
    });
    if let Err(e) = listed {
        if reporter.is_cancelled() {
            return Err(e);
        }
        log::info!("migrate --check: {e}");
    }
    Ok(files)
}

/// The file an `out of date: <path> (<kind>)` line names.
pub fn outdated_file(line: &str) -> Option<PathBuf> {
    let rest = line.strip_prefix("out of date: ")?;
    let path = rest.rsplit_once(" (").map_or(rest, |(path, _)| path);
    Some(PathBuf::from(path))
}

#[cfg(test)]
mod tests {
    use fanalor_testkit::Scratch;

    use super::*;

    #[test]
    fn rewrite_moves_the_manifest_and_answers_the_1_tag_it_was_at() {
        let dir = Scratch::new("hub-upgrade-rewrite");
        crate::fixtures::write_project(
            dir.path(),
            "my-game",
            r#"{ git = "https://e", tag = "v0.6.0" }"#,
        );
        assert_eq!(rewrite(dir.path(), "v0.6.1"), Ok("v0.6.0".to_owned()));
        let engine = engine::read(dir.path()).expect("reads");
        assert_eq!(engine.tag(), Some("v0.6.1"));
    }

    #[test]
    fn each_of_3_steps_reached_has_its_own_way_back() {
        let dir = Scratch::new("hub-upgrade-hint");
        if git::repository_of(dir.path()).is_none() {
            let backup = dir.join("kept");
            let hint = |reached| rollback_hint(dir.path(), reached, Some(&backup), false);
            assert_eq!(hint(Reached::Nothing), "Nothing was changed.");
            assert!(hint(Reached::Manifests).contains("Cargo.lock from"));
            assert!(hint(Reached::Everything).contains("everything in"));
        }
        std::fs::create_dir_all(dir.join(".git")).expect("a repository");
        let hint = |reached| rollback_hint(dir.path(), reached, None, true);
        assert!(hint(Reached::Manifests).contains("git checkout -- Cargo.toml Cargo.lock"));
        assert!(hint(Reached::Everything).contains("git checkout -- ."));
        // A lock git does not have: named from its backup, never as if
        // `git checkout` brought it back.
        let backup = dir.join("kept");
        let hint = |reached| rollback_hint(dir.path(), reached, Some(&backup), false);
        let manifests = hint(Reached::Manifests);
        assert!(
            manifests.contains("git checkout -- Cargo.toml`"),
            "{manifests}"
        );
        assert!(!manifests.contains("Cargo.toml Cargo.lock"), "{manifests}");
        assert!(manifests.contains("copy it back from"), "{manifests}");
        assert!(hint(Reached::Everything).contains("copy it back from"));
    }

    #[test]
    fn only_a_build_that_failed_after_migrating_says_how_to_go_on() {
        let on = go_on_hint("v0.7.0", true);
        assert!(on.contains("v0.7.0") && on.contains("press Open"), "{on}");
        assert!(on.ends_with('\n'), "the way back is the next line: {on}");
        assert_eq!(go_on_hint("v0.7.0", false), "");
    }

    #[test]
    fn a_lock_git_does_not_track_is_backed_up_and_a_tracked_one_is_not() {
        let dir = Scratch::new("hub-upgrade-untracked-lock");
        crate::fixtures::write_project(
            dir.path(),
            "my-game",
            r#"{ git = "https://e", tag = "v0.6.0" }"#,
        );
        std::fs::write(dir.join("Cargo.lock"), "the lock").expect("write");
        let upgrade = Upgrade {
            project: dir.to_path_buf(),
            tag: "v0.6.1".to_owned(),
        };
        let kept = upgrade
            .back_up(true, false)
            .expect("backed up")
            .expect("a backup");
        assert_eq!(
            std::fs::read_to_string(kept.folder().join("Cargo.lock")).expect("kept"),
            "the lock"
        );
        assert!(
            !kept.folder().join("Cargo.toml").exists(),
            "git has that one"
        );
        assert!(upgrade.back_up(true, true).expect("asked").is_none());
        let outside = upgrade
            .back_up(false, false)
            .expect("backed up")
            .expect("a backup");
        assert!(outside.folder().join("Cargo.toml").is_file());
    }

    #[test]
    fn migrate_check_names_2_files_and_other_lines_none() {
        let line = "out of date: game/assets/scenes/a b.ron (Scene)";
        assert_eq!(
            outdated_file(line),
            Some(PathBuf::from("game/assets/scenes/a b.ron"))
        );
        assert_eq!(
            outdated_file("out of date: x.anim.ron (Clip)"),
            Some(PathBuf::from("x.anim.ron"))
        );
        assert_eq!(outdated_file("3 of 4 files are out of date"), None);
    }
}
