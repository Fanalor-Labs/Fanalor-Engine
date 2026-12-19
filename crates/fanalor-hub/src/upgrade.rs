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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reached {
    /// Nothing was changed.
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
/// is in a repository, else from `backup`.
pub fn rollback_hint(folder: &Path, reached: Reached, backup: Option<&Path>) -> String {
    let in_git = git::repository_of(folder).is_some();
    match (reached, in_git, backup) {
        (Reached::Nothing, _, _) => "Nothing was changed.".to_owned(),
        (Reached::Manifests, true, _) => {
            "To go back, run `git checkout -- Cargo.toml Cargo.lock` in the project's folder."
                .to_owned()
        }
        (Reached::Everything, true, _) => {
            "To go back, run `git checkout -- .` in the project's folder.".to_owned()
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

impl Upgrade {
    /// Runs it, reporting through `reporter`: the editor's binary its
    /// build made. A failure ends with how to undo what was done.
    pub fn run(
        &self,
        reporter: &Reporter,
        toolchain: &Toolchain,
        git_program: &Path,
        paths: &HubPaths,
    ) -> Result<PathBuf, String> {
        let mut reached = Reached::Nothing;
        let mut backup = None;
        let done = self.steps(
            reporter,
            toolchain,
            git_program,
            paths,
            &mut reached,
            &mut backup,
        );
        done.map_err(|e| {
            let hint = rollback_hint(&self.project, reached, backup.as_ref().map(Backup::folder));
            format!("{e}\n\n{hint}")
        })
    }

    fn steps(
        &self,
        reporter: &Reporter,
        toolchain: &Toolchain,
        git_program: &Path,
        paths: &HubPaths,
        reached: &mut Reached,
        backup: &mut Option<Backup>,
    ) -> Result<PathBuf, String> {
        let in_git = git::repository_of(&self.project).is_some();
        if in_git {
            reporter.step("Checking for uncommitted changes");
            git::check_clean(git_program, &self.project)
                .map_err(|e| format!("Not upgraded: {e}"))?;
        } else {
            let was = engine::read(&self.project).map_err(|e| e.to_string())?;
            let kept = Backup::start(&self.project, was.label(), now())?;
            reporter.step(format!("Backing up into {}", kept.folder().display()));
            for file in ["Cargo.toml", "Cargo.lock"] {
                kept.keep(Path::new(file))?;
            }
            *backup = Some(kept);
        }
        reporter.step(format!("Moving the engine to {}", self.tag));
        rewrite(&self.project, &self.tag)?;
        *reached = Reached::Manifests;

        let layout = layout::read(&self.project).map_err(|e| e.to_string())?;
        let engine::EngineSource::Git { url, .. } = &layout.engine else {
            return Err("its engine is a path, which has no tag to move".to_owned());
        };
        reporter.step(format!("Taking the engine's Cargo.lock of {}", self.tag));
        match relock(&self.project, url, &self.tag)? {
            Relock::Reseeded => {}
            Relock::Left(why) => {
                log::info!("{}: {why}", self.project.display());
                reporter.line(&why);
            }
        }
        let plan = BuildPlan::new(&self.project, &layout, paths);
        let cargo = &toolchain.cargo;
        // The xtask that migrates is the project's own, compiled into the
        // new version's folder once it is handed back.
        build::run_with(reporter, cargo, &plan, |_| {
            if let Some(backup) = backup.as_ref() {
                reporter.step("Backing up the files the migration changes");
                for file in outdated(reporter, cargo, &plan)? {
                    backup.keep(&file)?;
                }
            }
            *reached = Reached::Everything;
            reporter.step("cargo xtask migrate");
            let migrate = ["xtask", "migrate"].map(str::to_owned);
            reporter.run(plan.cargo(cargo, &migrate), |l| reporter.line(l))
        })
    }
}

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
            let hint = |reached| rollback_hint(dir.path(), reached, Some(&backup));
            assert_eq!(hint(Reached::Nothing), "Nothing was changed.");
            assert!(hint(Reached::Manifests).contains("Cargo.lock from"));
            assert!(hint(Reached::Everything).contains("everything in"));
        }
        std::fs::create_dir_all(dir.join(".git")).expect("a repository");
        let hint = |reached| rollback_hint(dir.path(), reached, None);
        assert!(hint(Reached::Manifests).contains("git checkout -- Cargo.toml Cargo.lock"));
        assert!(hint(Reached::Everything).contains("git checkout -- ."));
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
