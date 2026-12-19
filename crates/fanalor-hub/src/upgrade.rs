//! Moving a project to another engine version: refused on uncommitted
//! changes, then every `fanalor-*` tag rewritten, `cargo update`, the
//! project's own `cargo xtask migrate`, and a build — what the guide's
//! "Upgrading the engine" says to do by hand (stage 184).

use std::path::{Path, PathBuf};

use crate::build::{self, BuildPlan};
use crate::engine;
use crate::git::{self, Unclean};
use crate::jobs::Reporter;
use crate::paths::HubPaths;
use crate::projects::layout;
use crate::toolchain::Toolchain;

/// One upgrade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upgrade {
    /// The project's root.
    pub project: PathBuf,
    /// The tag it moves to.
    pub tag: String,
}

/// Whether the project in `folder` may be upgraded now: `Unclean` when its
/// tracked files have uncommitted changes, so an upgrade can always be
/// undone with git.
pub fn check(git: &Path, folder: &Path) -> Result<(), Unclean> {
    git::check_clean(git, folder)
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

/// How to undo a failed upgrade of the project in `folder` from `was`.
pub fn rollback_hint(folder: &Path, was: &str) -> String {
    if git::repository_of(folder).is_some() {
        "To go back to where it was, run `git checkout -- .` in the project's folder.".to_owned()
    } else {
        format!(
            "To go back, set every fanalor-* tag in Cargo.toml back to \"{was}\", then run `cargo update`."
        )
    }
}

impl Upgrade {
    /// Runs it, reporting through `reporter`: the editor's binary its
    /// build made. A failure after the manifest changed ends with how to
    /// roll back.
    pub fn run(
        &self,
        reporter: &Reporter,
        toolchain: &Toolchain,
        git: &Path,
        paths: &HubPaths,
    ) -> Result<PathBuf, String> {
        reporter.step("Checking for uncommitted changes");
        check(git, &self.project).map_err(|e| format!("Not upgraded: {e}"))?;
        reporter.step(format!("Moving the engine to {}", self.tag));
        let was = rewrite(&self.project, &self.tag)?;
        self.after_rewrite(reporter, toolchain, paths)
            .map_err(|e| format!("{e}\n\n{}", rollback_hint(&self.project, &was)))
    }

    fn after_rewrite(
        &self,
        reporter: &Reporter,
        toolchain: &Toolchain,
        paths: &HubPaths,
    ) -> Result<PathBuf, String> {
        let layout = layout::read(&self.project).map_err(|e| e.to_string())?;
        let plan = BuildPlan::new(&self.project, &layout, paths);
        let cargo = &toolchain.cargo;
        reporter.step("cargo update");
        reporter.run(plan.cargo(cargo, &["update".to_owned()]), |l| {
            reporter.line(l)
        })?;
        // The xtask that migrates is the project's own, compiled into the
        // new version's folder: its members are claimed first.
        let metadata = build::read_metadata(reporter, cargo, &plan)?;
        build::hand_back(reporter, cargo, &plan, &metadata)?;
        reporter.step("cargo xtask migrate");
        let migrate = ["xtask", "migrate"].map(str::to_owned);
        reporter.run(plan.cargo(cargo, &migrate), |l| reporter.line(l))?;
        build::compile(reporter, cargo, &plan, &metadata)
    }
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
    fn outside_git_the_rollback_names_the_old_tag() {
        let dir = Scratch::new("hub-upgrade-hint");
        let hint = rollback_hint(dir.path(), "v0.6.0");
        if git::repository_of(dir.path()).is_none() {
            assert!(hint.contains("\"v0.6.0\""), "{hint}");
        }
        std::fs::create_dir_all(dir.join(".git")).expect("a repository");
        assert!(rollback_hint(dir.path(), "v0.6.0").contains("git checkout -- ."));
    }
}
