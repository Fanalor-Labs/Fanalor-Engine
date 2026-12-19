//! The list on disk: `projects.ron` in the Hub's folder.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{same_folder, Project, ProjectList};

/// The list file's format version.
pub const LIST_VERSION: u32 = 1;

/// The file as written.
#[derive(Debug, Serialize, Deserialize)]
struct ListFile {
    version: u32,
    #[serde(default)]
    projects: Vec<Project>,
}

/// Why the list could not be read or kept.
///
/// Non-exhaustive: a 0.6.x patch may add a reason (stage 173b):
///
/// ```compile_fail
/// use fanalor_hub::projects::ListError;
///
/// fn said(e: &ListError) -> &'static str {
///     match e {
///         ListError::Io { .. } => "io",
///         ListError::Malformed { .. } => "malformed",
///         ListError::Newer { .. } => "newer",
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ListError {
    /// The file could not be read or written.
    Io {
        /// The file.
        path: PathBuf,
        /// What the system said.
        message: String,
    },
    /// The file is not a list: it was moved aside to `kept`, and the Hub
    /// starts from an empty one.
    Malformed {
        /// Where the unreadable file is now.
        kept: PathBuf,
        /// What the parser said.
        message: String,
    },
    /// The file was written by a newer Hub; it is left as it is.
    Newer {
        /// The file.
        path: PathBuf,
        /// Its version.
        version: u32,
    },
}

impl fmt::Display for ListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, message } => write!(f, "{}: {message}", path.display()),
            Self::Malformed { kept, message } => write!(
                f,
                "the project list could not be read ({message}); it was kept as {} and the list starts empty",
                kept.display()
            ),
            Self::Newer { path, version } => write!(
                f,
                "{} is version {version}, written by a newer Fanalor Hub (this one reads {LIST_VERSION}); it is left untouched",
                path.display()
            ),
        }
    }
}

impl std::error::Error for ListError {}

/// The first thing read of a list file: its version, whatever follows.
#[derive(Debug, Deserialize)]
struct VersionOnly {
    version: u32,
}

/// What a list file holds.
enum Read {
    /// No file yet.
    Nothing,
    /// The projects in it.
    Projects(Vec<Project>),
}

/// Why a list file was not read.
enum Unread {
    /// It is a newer Hub's, or could not be opened: an error to give.
    Refused(ListError),
    /// It is not a list: what the parser said.
    Malformed(String),
}

/// Reads `file` without changing it: a newer version is refused before the
/// rest of it is parsed, so its format never has to be understood here.
fn read(file: &Path) -> Result<Read, Unread> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Read::Nothing),
        Err(e) => return Err(Unread::Refused(io(file, &e))),
    };
    if let Ok(found) = ron::from_str::<VersionOnly>(&text) {
        if found.version > LIST_VERSION {
            return Err(Unread::Refused(ListError::Newer {
                path: file.to_owned(),
                version: found.version,
            }));
        }
    }
    ron::from_str::<ListFile>(&text)
        .map(|read| Read::Projects(read.projects))
        .map_err(|e| Unread::Malformed(e.to_string()))
}

impl ProjectList {
    /// The list kept in `file`: empty when there is no file yet.
    ///
    /// A file that is not a list is moved aside
    /// (`projects.ron.unreadable-<seconds>`) rather than written over on
    /// the next save, and the error says where; a newer version is refused
    /// and left untouched, so this Hub never rewrites what it cannot read
    /// (the caller keeps a [`read_only`](Self::read_only) list instead).
    pub fn load(file: impl Into<PathBuf>) -> Result<Self, ListError> {
        let file = file.into();
        match read(&file) {
            Ok(Read::Nothing) => Ok(Self::empty(file)),
            Ok(Read::Projects(projects)) => {
                let mut list = Self::empty(file);
                list.take(projects);
                list.base.clone_from(&list.projects);
                Ok(list)
            }
            Err(Unread::Malformed(message)) => {
                let kept = set_aside(&file)?;
                Err(ListError::Malformed { kept, message })
            }
            Err(Unread::Refused(error)) => Err(error),
        }
    }

    /// Adds each of `projects` the list has not got: a file edited by hand
    /// may name a folder twice.
    fn take(&mut self, projects: Vec<Project>) {
        for project in projects {
            if let Err(e) = self.add(project) {
                log::warn!("{e}; the second entry is dropped");
            }
        }
    }

    /// Writes the list to its file, creating the Hub's folder if needed.
    ///
    /// Another Hub may have saved since this one read the file: under a
    /// lock on `projects.ron.lock`, the file is read again and this list's
    /// own changes since it was read — projects added, removed, opened —
    /// are made to it, and the result is what is written and what this
    /// list then holds. Written to a file of this process's own first,
    /// then renamed over the old one, so a crash mid-write leaves the
    /// previous list. A read-only list is never written.
    pub fn save(&mut self) -> Result<(), ListError> {
        if let Some(reason) = &self.read_only {
            return Err(ListError::Io {
                path: self.file.clone(),
                message: format!("not saved: {reason}"),
            });
        }
        let lock = crate::lock::lock(&self.file.with_extension("ron.lock")).map_err(|message| {
            ListError::Io {
                path: self.file.clone(),
                message,
            }
        })?;
        let on_disk = match read(&self.file) {
            Ok(Read::Nothing) => Vec::new(),
            Ok(Read::Projects(projects)) => projects,
            Err(Unread::Refused(error @ ListError::Newer { .. })) => {
                self.read_only = Some(error.to_string());
                return Err(error);
            }
            Err(Unread::Refused(error)) => return Err(error),
            // Unreadable now: set aside again, and this list written whole.
            Err(Unread::Malformed(_)) => {
                set_aside(&self.file)?;
                Vec::new()
            }
        };
        let merged = self.merged(on_disk);
        let file = ListFile {
            version: LIST_VERSION,
            projects: merged.projects.clone(),
        };
        let text =
            ron::ser::to_string_pretty(&file, ron::ser::PrettyConfig::default()).map_err(|e| {
                ListError::Io {
                    path: self.file.clone(),
                    message: e.to_string(),
                }
            })?;
        let partial = self
            .file
            .with_extension(format!("ron.{}.partial", std::process::id()));
        std::fs::write(&partial, text).map_err(|e| io(&partial, &e))?;
        std::fs::rename(&partial, &self.file).map_err(|e| io(&self.file, &e))?;
        drop(lock);
        self.projects = merged.projects;
        self.base.clone_from(&self.projects);
        Ok(())
    }

    /// `on_disk` with this list's changes since it was read made to it.
    fn merged(&self, on_disk: Vec<Project>) -> Self {
        let mut merged = Self::empty(&self.file);
        merged.take(on_disk);
        for gone in &self.base {
            if self.get(&gone.folder).is_none() {
                merged.remove(&gone.folder);
            }
        }
        for mine in &self.projects {
            let was = self
                .base
                .iter()
                .find(|p| same_folder(&p.folder, &mine.folder));
            match merged
                .projects
                .iter_mut()
                .find(|p| same_folder(&p.folder, &mine.folder))
            {
                Some(theirs) => theirs.last_opened = theirs.last_opened.max(mine.last_opened),
                // Added here, or kept here while another Hub removed it:
                // only an entry this list added is put back.
                None if was.is_none() => merged.projects.push(mine.clone()),
                None => {}
            }
        }
        merged.sort();
        merged
    }
}

/// Moves the unreadable `file` aside, to a name no earlier one has; where.
fn set_aside(file: &Path) -> Result<PathBuf, ListError> {
    let seconds = super::now();
    let mut kept = file.with_extension(format!("ron.unreadable-{seconds}"));
    let mut n = 1;
    while kept.exists() {
        kept = file.with_extension(format!("ron.unreadable-{seconds}-{n}"));
        n += 1;
    }
    std::fs::rename(file, &kept).map_err(|e| io(file, &e))?;
    Ok(kept)
}

fn io(path: &Path, error: &std::io::Error) -> ListError {
    ListError::Io {
        path: path.to_owned(),
        message: error.to_string(),
    }
}
