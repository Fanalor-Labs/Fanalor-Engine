//! The list on disk: `projects.ron` in the Hub's folder.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{Project, ProjectList};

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

impl ProjectList {
    /// The list kept in `file`: empty when there is no file yet.
    ///
    /// A file that is not a list is moved aside (`projects.ron.unreadable`)
    /// rather than written over on the next save, and the error says
    /// where; a newer version is refused, so this Hub never rewrites what
    /// it cannot read.
    pub fn load(file: impl Into<PathBuf>) -> Result<Self, ListError> {
        let file = file.into();
        let text = match std::fs::read_to_string(&file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::empty(file)),
            Err(e) => return Err(io(&file, &e)),
        };
        match ron::from_str::<ListFile>(&text) {
            Ok(read) if read.version > LIST_VERSION => Err(ListError::Newer {
                path: file,
                version: read.version,
            }),
            Ok(read) => {
                let mut list = Self::empty(file);
                for project in read.projects {
                    // A file edited by hand may name a folder twice.
                    if let Err(e) = list.add(project) {
                        log::warn!("{e}; the second entry is dropped");
                    }
                }
                Ok(list)
            }
            Err(e) => {
                let kept = file.with_extension("ron.unreadable");
                std::fs::rename(&file, &kept).map_err(|e| io(&file, &e))?;
                Err(ListError::Malformed {
                    kept,
                    message: e.to_string(),
                })
            }
        }
    }

    /// Writes the list to its file, creating the Hub's folder if needed:
    /// to a temporary file first, then renamed over the old one, so a
    /// crash mid-write leaves the previous list.
    pub fn save(&self) -> Result<(), ListError> {
        if let Some(folder) = self.file.parent() {
            std::fs::create_dir_all(folder).map_err(|e| io(folder, &e))?;
        }
        let file = ListFile {
            version: LIST_VERSION,
            projects: self.projects.clone(),
        };
        let text =
            ron::ser::to_string_pretty(&file, ron::ser::PrettyConfig::default()).map_err(|e| {
                ListError::Io {
                    path: self.file.clone(),
                    message: e.to_string(),
                }
            })?;
        let partial = self.file.with_extension("ron.partial");
        std::fs::write(&partial, text).map_err(|e| io(&partial, &e))?;
        std::fs::rename(&partial, &self.file).map_err(|e| io(&self.file, &e))
    }
}

fn io(path: &Path, error: &std::io::Error) -> ListError {
    ListError::Io {
        path: path.to_owned(),
        message: error.to_string(),
    }
}
