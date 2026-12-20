//! Building a project's editor: one `cargo build` of the editor and the
//! game together — the editor's stamp accepts only a game built with it —
//! with its progress read from `--message-format json`.
//!
//! **Shared per engine version.** Every project on engine tag V compiles
//! into one build folder, `<hub>/build/<V>/`, cargo's `build.build-dir`:
//! the engine and the editor library compile once per version and every
//! project on V reuses them. The final files — the editor's binary and
//! the game's library beside it, where the editor looks — land in the
//! project's own `target/`, so two projects never overwrite each other's
//! editor. A project on a path engine builds alone in its `target/`.
//!
//! Cargo keys a workspace member's compiled files by its name and its
//! path in the workspace, not by which workspace, so two projects with a
//! member of one name would hand each other their builds ([`owners`]).

mod messages;
pub mod metadata;
pub mod owners;
mod progress;
mod run;

use std::path::{Path, PathBuf};
use std::process::Command;

pub use messages::{parse_line, Artifact, CargoMessage};
pub use progress::Progress;
pub use run::{compile, hand_back, outcome, read_metadata, run, run_with, LOCK_FILE};

use crate::engine::EngineSource;
use crate::paths::HubPaths;
use crate::process::command;
use crate::projects::Layout;

/// The folders one project builds in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildFolders {
    /// Where the editor's binary and the game's library are put: always
    /// the project's own `target/`.
    pub target: PathBuf,
    /// Where everything is compiled: the version's shared folder, or the
    /// project's `target/` when it builds alone.
    pub build: PathBuf,
    /// Whether `build` is shared with other projects on the version.
    pub shared: bool,
}

impl BuildFolders {
    /// The folders for the project at `project` on `engine`.
    pub fn for_project(project: &Path, engine: &EngineSource, paths: &HubPaths) -> Self {
        let target = project.join("target");
        match engine {
            EngineSource::Git { tag, .. } => Self {
                target,
                build: paths.build_dir(tag),
                shared: true,
            },
            EngineSource::Path(_) => Self {
                build: target.clone(),
                target,
                shared: false,
            },
        }
    }

    /// The environment every cargo the project runs is given — the
    /// Hub's builds, its updates and tasks, and the editor it launches,
    /// whose hot reload rebuilds the game into the same folders. Both are
    /// set, so a `CARGO_TARGET_DIR` the user exported does not move them.
    pub fn env(&self) -> [(&'static str, &Path); 2] {
        [
            ("CARGO_TARGET_DIR", &self.target),
            ("CARGO_BUILD_BUILD_DIR", &self.build),
        ]
    }
}

/// One build of a project's editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildPlan {
    /// The project's root.
    pub project: PathBuf,
    /// The editor crate's package, whose binary is launched.
    pub editor: String,
    /// The game crate's package, built with it.
    pub game: String,
    /// Where it builds.
    pub folders: BuildFolders,
}

impl BuildPlan {
    /// The build of the project at `project`, as `layout` describes it.
    pub fn new(project: &Path, layout: &Layout, paths: &HubPaths) -> Self {
        Self {
            project: project.to_owned(),
            editor: layout.editor_package.clone(),
            game: layout.game_package.clone(),
            folders: BuildFolders::for_project(project, &layout.engine, paths),
        }
    }

    /// `cargo`'s arguments for a build of `packages` — the members
    /// [`Metadata::packages`](metadata::Metadata::packages) names, the set
    /// the editor's hot reload builds.
    pub fn args(&self, packages: &[String]) -> Vec<String> {
        let mut args: Vec<String> = ["build", "--message-format", "json", "--color", "never"]
            .map(str::to_owned)
            .into();
        for package in packages {
            args.extend(["--package".to_owned(), package.clone()]);
        }
        args
    }

    /// `cargo` (the toolchain's) with `args` in this project, in its
    /// folders.
    pub fn cargo(&self, cargo: &Path, args: &[String]) -> Command {
        let mut command = command(cargo);
        command
            .args(args)
            .current_dir(&self.project)
            .envs(self.folders.env());
        command
    }
}

#[cfg(test)]
mod tests;
