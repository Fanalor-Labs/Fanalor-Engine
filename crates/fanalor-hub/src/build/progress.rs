//! A build's progress as the Hub shows it: crates done of the total, the
//! errors, and the editor's binary once it is built.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use super::messages::CargoMessage;

/// What a build has done so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    done: HashSet<String>,
    compiled: HashSet<String>,
    total: usize,
    errors: Vec<String>,
    warnings: usize,
    executables: BTreeMap<String, PathBuf>,
    finished: Option<bool>,
}

impl Progress {
    /// A build of `total` crates, none done yet. The total is the
    /// estimate [`metadata`](super::metadata) gives; it grows if the build
    /// does more.
    pub fn new(total: usize) -> Self {
        Self {
            total,
            ..Self::default()
        }
    }

    /// Takes in one message of the build's stream.
    pub fn feed(&mut self, message: &CargoMessage) {
        match message {
            CargoMessage::Artifact(artifact) => {
                // A crate is done once any of its units is: its build
                // script and its library are one crate to the user.
                self.done.insert(artifact.package_id.clone());
                if !artifact.fresh {
                    self.compiled.insert(artifact.package_id.clone());
                }
                if let Some(executable) = &artifact.executable {
                    self.executables
                        .insert(artifact.target.clone(), executable.clone());
                }
            }
            CargoMessage::Diagnostic { level, rendered } => match level.as_str() {
                "error" | "error: internal compiler error" => self.errors.push(rendered.clone()),
                "warning" => self.warnings += 1,
                _ => {}
            },
            CargoMessage::Finished { success } => self.finished = Some(*success),
            CargoMessage::Other => {}
        }
    }

    /// Crates done: compiled, or found already built.
    pub fn done(&self) -> usize {
        self.done.len()
    }

    /// Crates in the build: the estimate, or the count done when that is
    /// more — or, once the build has succeeded, the count done. The
    /// estimate counts the packages the workspace resolves; a build of two
    /// of its members may compile fewer (features only another member
    /// turns on), so a finished build says what it did.
    pub fn total(&self) -> usize {
        if self.finished == Some(true) {
            self.done()
        } else {
            self.total.max(self.done())
        }
    }

    /// The packages this build found built and compiled nothing of, by
    /// package id.
    pub fn fresh(&self) -> impl Iterator<Item = &str> {
        self.done.difference(&self.compiled).map(String::as_str)
    }

    /// The compiler's errors, each as a terminal shows it.
    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    /// How many warnings the compiler gave.
    pub fn warnings(&self) -> usize {
        self.warnings
    }

    /// The executable the binary target `name` was built as in this build.
    pub fn executable(&self, name: &str) -> Option<&Path> {
        self.executables.get(name).map(PathBuf::as_path)
    }

    /// Whether the build ended, and if so whether it built.
    pub fn finished(&self) -> Option<bool> {
        self.finished
    }
}
