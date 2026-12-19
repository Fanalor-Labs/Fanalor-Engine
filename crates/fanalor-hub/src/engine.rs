//! Which engine a project is built with: the `fanalor-*` lines of its root
//! `Cargo.toml`, all at one git tag, or all by path.
//!
//! A standalone project (stage 184) names every engine crate it uses in its
//! root manifest's `[workspace.dependencies]`, one tag for all of them, so
//! the tag is the project's engine version. Read with `toml_edit`, which the
//! upgrade's rewrite ([`retag`]) uses too.

mod retag;

use std::fmt;
use std::path::{Path, PathBuf};

use toml_edit::{DocumentMut, TableLike};

pub use retag::retag;

/// The prefix every engine crate's name starts with.
pub const ENGINE_PREFIX: &str = "fanalor-";

/// Where a project takes the engine from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineSource {
    /// A git repository at a tag: a released version.
    Git {
        /// The repository, as the manifest spells it.
        url: String,
        /// The tag, `v0.6.0`.
        tag: String,
    },
    /// An engine checkout on this machine, for engine work and CI.
    Path(PathBuf),
}

impl EngineSource {
    /// What the list shows: the tag, or `path`.
    pub fn label(&self) -> &str {
        match self {
            Self::Git { tag, .. } => tag,
            Self::Path(_) => "path",
        }
    }

    /// The tag, for a project on a released version.
    pub fn tag(&self) -> Option<&str> {
        match self {
            Self::Git { tag, .. } => Some(tag),
            Self::Path(_) => None,
        }
    }
}

/// Why a project's engine could not be read.
///
/// Non-exhaustive: a 0.6.x patch may add a reason, so a `match` on it
/// outside this crate needs a `_` arm (stage 173b):
///
/// ```compile_fail
/// use fanalor_hub::engine::EngineError;
///
/// fn said(e: &EngineError) -> &'static str {
///     match e {
///         EngineError::Unreadable { .. } => "unreadable",
///         EngineError::Malformed(_) => "malformed",
///         EngineError::NoEngine => "no engine",
///         EngineError::Mixed { .. } => "mixed",
///         EngineError::Unsupported { .. } => "unsupported",
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EngineError {
    /// The manifest could not be read from disk.
    Unreadable {
        /// The file.
        path: PathBuf,
        /// What the system said.
        message: String,
    },
    /// The manifest is not TOML.
    Malformed(String),
    /// `[workspace.dependencies]` names no `fanalor-*` crate: not a
    /// standalone project.
    NoEngine,
    /// Two engine crates at different tags, or one by path and one by tag.
    Mixed {
        /// The first crate's source, as read.
        first: String,
        /// The one that differs.
        other: String,
    },
    /// An engine crate taken some other way: a branch, a commit, crates.io.
    Unsupported {
        /// The crate.
        krate: String,
        /// How it is taken.
        form: String,
    },
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable { path, message } => {
                write!(f, "cannot read {}: {message}", path.display())
            }
            Self::Malformed(message) => write!(f, "its Cargo.toml is not valid TOML: {message}"),
            Self::NoEngine => write!(
                f,
                "its root Cargo.toml names no fanalor-* crate in [workspace.dependencies]: not a standalone project"
            ),
            Self::Mixed { first, other } => write!(
                f,
                "its engine crates disagree ({first} and {other}): every fanalor-* line must name one tag, or all a path"
            ),
            Self::Unsupported { krate, form } => write!(
                f,
                "{krate} is taken by {form}; the Hub reads a git tag or a path"
            ),
        }
    }
}

impl std::error::Error for EngineError {}

/// The root manifest of the project in `folder`.
pub fn manifest_path(folder: &Path) -> PathBuf {
    folder.join("Cargo.toml")
}

/// The engine the project in `folder` is built with, from its root
/// `Cargo.toml`.
pub fn read(folder: &Path) -> Result<EngineSource, EngineError> {
    let path = manifest_path(folder);
    let text = std::fs::read_to_string(&path).map_err(|e| EngineError::Unreadable {
        path: path.clone(),
        message: e.to_string(),
    })?;
    read_manifest(&text, folder)
}

/// [`read`], from the manifest's text; a path is resolved against `folder`.
pub fn read_manifest(text: &str, folder: &Path) -> Result<EngineSource, EngineError> {
    let document: DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| EngineError::Malformed(e.message().to_owned()))?;
    let mut found: Option<(String, EngineSource)> = None;
    for (krate, entry) in engine_entries(&document) {
        let source = source_of(krate, entry, folder)?;
        match &found {
            None => found = Some((krate.to_owned(), source)),
            Some((first, seen)) if !agrees(seen, &source) => {
                return Err(EngineError::Mixed {
                    first: format!("{first} at {}", describe(seen)),
                    other: format!("{krate} at {}", describe(&source)),
                });
            }
            Some(_) => {}
        }
    }
    found.map(|(_, source)| source).ok_or(EngineError::NoEngine)
}

/// Each `fanalor-*` entry of `[workspace.dependencies]`, as a table.
fn engine_entries(document: &DocumentMut) -> Vec<(&str, &dyn TableLike)> {
    let Some(dependencies) = document
        .get("workspace")
        .and_then(|workspace| workspace.get("dependencies"))
        .and_then(|item| item.as_table_like())
    else {
        return Vec::new();
    };
    dependencies
        .iter()
        .filter(|(name, _)| name.starts_with(ENGINE_PREFIX))
        .filter_map(|(name, item)| item.as_table_like().map(|table| (name, table)))
        .collect()
}

/// How one engine crate is taken.
fn source_of(
    krate: &str,
    entry: &dyn TableLike,
    folder: &Path,
) -> Result<EngineSource, EngineError> {
    let text = |key: &str| entry.get(key).and_then(|item| item.as_str());
    if let Some(path) = text("path") {
        return Ok(EngineSource::Path(folder.join(path)));
    }
    let unsupported = |form: &str| EngineError::Unsupported {
        krate: krate.to_owned(),
        form: form.to_owned(),
    };
    let Some(url) = text("git") else {
        return Err(unsupported("a crates.io version"));
    };
    match text("tag") {
        Some(tag) => Ok(EngineSource::Git {
            url: url.to_owned(),
            tag: tag.to_owned(),
        }),
        None if entry.contains_key("branch") => Err(unsupported("a git branch")),
        None if entry.contains_key("rev") => Err(unsupported("a git commit")),
        None => Err(unsupported("git with no tag")),
    }
}

/// Whether two crates' sources are one engine: the same tag of the same
/// repository, or both paths (each crate has its own folder).
fn agrees(a: &EngineSource, b: &EngineSource) -> bool {
    match (a, b) {
        (EngineSource::Path(_), EngineSource::Path(_)) => true,
        (a, b) => a == b,
    }
}

fn describe(source: &EngineSource) -> String {
    match source {
        EngineSource::Git { url, tag } => format!("{url} {tag}"),
        EngineSource::Path(path) => format!("path {}", path.display()),
    }
}

#[cfg(test)]
mod tests;
