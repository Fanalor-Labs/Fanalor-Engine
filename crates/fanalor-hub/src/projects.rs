//! The projects the Hub knows: a name, a folder and when it was last
//! opened, kept in the Hub's folder ([`store`]). What each project *is* —
//! its engine, its game, its editor — is read from the folder itself
//! ([`layout`]), so the list never disagrees with the project.
//!
//! Removing a project removes it from this list only: the Hub never
//! deletes a project's folder.

pub mod layout;
mod store;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use layout::{Layout, LayoutError};
pub use store::{ListError, LIST_VERSION};

/// One project in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// What the list calls it: the game's name when it was added.
    pub name: String,
    /// The project's root, where its workspace `Cargo.toml` is.
    pub folder: PathBuf,
    /// When the Hub last opened its editor, in seconds since 1970; `None`
    /// before the first time.
    #[serde(default)]
    pub last_opened: Option<u64>,
}

impl Project {
    /// A project at `folder` called `name`, never opened.
    pub fn new(name: impl Into<String>, folder: impl Into<PathBuf>) -> Self {
        Self {
            name: name.into(),
            folder: folder.into(),
            last_opened: None,
        }
    }

    /// Whether its folder is gone: moved, renamed or deleted outside the
    /// Hub. A missing project stays in the list until it is removed from it.
    pub fn is_missing(&self) -> bool {
        !self.folder.is_dir()
    }
}

/// The list, and the file it is kept in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectList {
    projects: Vec<Project>,
    file: PathBuf,
    /// The projects as last read from or written to the file: what this
    /// list changed since is what a save makes to the file as it is now.
    base: Vec<Project>,
    /// Why the file must not be written, when it must not.
    read_only: Option<String>,
}

impl ProjectList {
    /// An empty list kept in `file`, which is not read.
    pub fn empty(file: impl Into<PathBuf>) -> Self {
        Self {
            projects: Vec::new(),
            file: file.into(),
            base: Vec::new(),
            read_only: None,
        }
    }

    /// An empty list over `file` that is never saved, because of `reason`:
    /// the file is a newer Hub's, or could not be read.
    pub fn read_only(file: impl Into<PathBuf>, reason: impl Into<String>) -> Self {
        let mut list = Self::empty(file);
        list.read_only = Some(reason.into());
        list
    }

    /// Why the list is not saved, when it is not.
    pub fn read_only_reason(&self) -> Option<&str> {
        self.read_only.as_deref()
    }

    /// The projects, most recently opened first, then by name.
    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    /// The file the list is kept in.
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// The project at `folder`, if the list has it.
    pub fn get(&self, folder: &Path) -> Option<&Project> {
        self.projects
            .iter()
            .find(|p| same_folder(&p.folder, folder))
    }

    /// Adds `project`; refused when the list already has its folder.
    pub fn add(&mut self, project: Project) -> Result<(), String> {
        if let Some(known) = self.get(&project.folder) {
            return Err(format!(
                "{} is in the list already, as {}",
                project.folder.display(),
                known.name
            ));
        }
        self.projects.push(project);
        self.sort();
        Ok(())
    }

    /// Takes the project at `folder` off the list, leaving its folder as
    /// it is; whether it was there.
    pub fn remove(&mut self, folder: &Path) -> bool {
        let before = self.projects.len();
        self.projects.retain(|p| !same_folder(&p.folder, folder));
        self.projects.len() != before
    }

    /// Records that the project at `folder` was opened at `now` (seconds
    /// since 1970).
    pub fn opened(&mut self, folder: &Path, now: u64) {
        if let Some(project) = self
            .projects
            .iter_mut()
            .find(|p| same_folder(&p.folder, folder))
        {
            project.last_opened = Some(now);
        }
        self.sort();
    }

    fn sort(&mut self) {
        self.projects.sort_by(|a, b| {
            b.last_opened
                .cmp(&a.last_opened)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
    }
}

/// Whether two folders are one: equal as written, or as the file system
/// resolves them while both exist.
pub fn same_folder(a: &Path, b: &Path) -> bool {
    a == b
        || matches!(
            (std::fs::canonicalize(a), std::fs::canonicalize(b)),
            (Ok(a), Ok(b)) if a == b
        )
}

/// Seconds since 1970, now.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// How long ago `then` was, at `now`, as the list says it: "just now",
/// "5 minutes ago", "3 days ago"; "never" for `None`.
pub fn ago(then: Option<u64>, now: u64) -> String {
    let Some(then) = then else {
        return "never".to_owned();
    };
    let seconds = now.saturating_sub(then);
    let (count, unit) = match seconds {
        0..=59 => return "just now".to_owned(),
        60..=3_599 => (seconds / 60, "minute"),
        3_600..=86_399 => (seconds / 3_600, "hour"),
        _ => (seconds / 86_400, "day"),
    };
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural} ago")
}

#[cfg(test)]
mod tests;
