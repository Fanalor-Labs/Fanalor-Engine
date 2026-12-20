//! What a standalone project is made of (stage 184): a root `Cargo.toml`
//! naming the engine, `game/` with its `build.ron`, and `editor/`, the
//! binary that opens it. Read from the folder each time, never stored.

use std::fmt;
use std::path::{Path, PathBuf};

use fanalor_player::Manifest;
use toml_edit::DocumentMut;

use crate::engine::{self, EngineError, EngineSource};

/// The game's folder in a project.
pub const GAME_FOLDER: &str = "game";
/// The editor crate's folder in a project.
pub const EDITOR_FOLDER: &str = "editor";

/// A project's parts, as its files say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The engine it is built with.
    pub engine: EngineSource,
    /// The game's name, from its `build.ron`.
    pub name: String,
    /// The game crate's package, which `build.ron` names.
    pub game_package: String,
    /// The editor crate's package.
    pub editor_package: String,
    /// `game/build.ron`, which the editor opens with `--game`.
    pub manifest: PathBuf,
}

/// Why a folder is not a standalone project.
///
/// Non-exhaustive: a 0.6.x patch may add a reason (stage 173b):
///
/// ```compile_fail
/// use fanalor_hub::projects::LayoutError;
///
/// fn said(e: &LayoutError) -> &'static str {
///     match e {
///         LayoutError::NotAFolder(_) => "not a folder",
///         LayoutError::Engine(_) => "engine",
///         LayoutError::Part { .. } => "part",
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum LayoutError {
    /// Nothing is there, or it is a file.
    NotAFolder(PathBuf),
    /// Its root `Cargo.toml` does not name one engine.
    Engine(EngineError),
    /// A part is missing or unreadable.
    Part {
        /// The file the part is read from.
        path: PathBuf,
        /// What is wrong with it.
        problem: String,
    },
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAFolder(path) => write!(f, "{} is not a folder", path.display()),
            Self::Engine(e) => e.fmt(f),
            Self::Part { path, problem } => write!(
                f,
                "{}: {problem} (a standalone project has game/build.ron and editor/, as `cargo xtask new-game --standalone` writes it)",
                path.display()
            ),
        }
    }
}

impl std::error::Error for LayoutError {}

impl From<EngineError> for LayoutError {
    fn from(error: EngineError) -> Self {
        Self::Engine(error)
    }
}

/// The parts of the project in `folder`; an error naming the first part
/// that is missing.
pub fn read(folder: &Path) -> Result<Layout, LayoutError> {
    if !folder.is_dir() {
        return Err(LayoutError::NotAFolder(folder.to_owned()));
    }
    let engine = engine::read(folder)?;
    let manifest = folder.join(GAME_FOLDER).join(fanalor_player::MANIFEST_FILE);
    let game = Manifest::load(&manifest).map_err(|e| LayoutError::Part {
        path: manifest.clone(),
        problem: e.to_string(),
    })?;
    let game_package = game
        .game
        .as_ref()
        .map(|binary| binary.package.clone())
        .ok_or_else(|| LayoutError::Part {
            path: manifest.clone(),
            problem: "it names no game crate (`game: (package: …)`)".to_owned(),
        })?;
    let editor_manifest = folder.join(EDITOR_FOLDER).join("Cargo.toml");
    let editor_package = package_name(&editor_manifest)?;
    Ok(Layout {
        engine,
        name: game.name,
        game_package,
        editor_package,
        manifest,
    })
}

/// `[package] name` of the manifest at `path`.
fn package_name(path: &Path) -> Result<String, LayoutError> {
    let part = |problem: String| LayoutError::Part {
        path: path.to_owned(),
        problem,
    };
    let text = std::fs::read_to_string(path).map_err(|e| part(e.to_string()))?;
    let document: DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| part(e.message().to_owned()))?;
    document
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(|name| name.as_str())
        .map(str::to_owned)
        .ok_or_else(|| part("it has no [package] name".to_owned()))
}
