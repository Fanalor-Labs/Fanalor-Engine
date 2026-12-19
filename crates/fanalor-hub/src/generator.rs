//! Making a new project: stage 184's standalone template, called as a
//! library function — not `cargo xtask new-game` as a process — so the Hub
//! needs no engine checkout to make one.
//!
//! The one place the Hub meets 184's generator. The window and the jobs
//! see only [`Generator`], so a test gives them a stand-in, and wiring a
//! change of 184's API touches this file alone.

use std::path::{Path, PathBuf};

use fanalor_build::new_game::standalone::{self, Engine};
use fanalor_build::new_game::Names;

use crate::engine::{self, EngineSource};

/// Which defaults a new project starts from, as `new-game` and `--3d`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dimension {
    /// A side-view character walking and jumping.
    #[default]
    D2,
    /// A character walking under a camera rig.
    D3,
}

/// A project to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProject {
    /// The game's package name, which names its folder: `my-game`.
    pub name: String,
    /// Its defaults.
    pub dimension: Dimension,
    /// The folder it is made in.
    pub parent: PathBuf,
    /// The engine it is pinned to.
    pub engine: EngineSource,
}

impl NewProject {
    /// The folder the project will be: `<parent>/<name>`.
    pub fn folder(&self) -> PathBuf {
        self.parent.join(&self.name)
    }
}

/// What makes projects.
pub trait Generator: Send + Sync {
    /// Whether `name` is a name the template takes for `dimension`: the
    /// names `cargo xtask new-game` refuses are refused here, with its
    /// reason.
    fn check_name(&self, name: &str, dimension: Dimension) -> Result<(), String>;

    /// Writes `request`'s project into [`NewProject::folder`], which must
    /// not exist; the folder made.
    fn generate(&self, request: &NewProject) -> Result<PathBuf, String>;
}

/// The engine's own template, the one this Hub was built with: stage
/// 184's `fanalor_build::new_game::standalone`, the workspace `cargo xtask
/// new-game --standalone` writes — the game, `<game>-editor`,
/// `<game>-xtask`, `<game>-mcp`, its CI — pinned to the request's tag (its
/// `Cargo.lock` the engine's when the tag is this Hub's own) or path.
#[derive(Debug, Clone, Copy, Default)]
pub struct EngineTemplate;

impl Generator for EngineTemplate {
    fn check_name(&self, name: &str, dimension: Dimension) -> Result<(), String> {
        let names = Names::new(name, None)?;
        standalone::refuses(&names, template_dimension(dimension))
    }

    fn generate(&self, request: &NewProject) -> Result<PathBuf, String> {
        let names = Names::new(&request.name, None)?;
        let engine = match &request.engine {
            EngineSource::Git { url, tag } => Engine::Git {
                url: url.clone(),
                tag: tag.clone(),
            },
            EngineSource::Path(root) => Engine::Path(root.clone()),
        };
        standalone::create(
            &request.folder(),
            &names,
            template_dimension(request.dimension),
            &engine,
        )
    }
}

/// The template's dimension for the Hub's.
fn template_dimension(dimension: Dimension) -> fanalor_build::new_game::Dimension {
    match dimension {
        Dimension::D2 => fanalor_build::new_game::Dimension::D2,
        Dimension::D3 => fanalor_build::new_game::Dimension::D3,
    }
}

/// Makes `request`'s project with `generator`, refusing a folder that
/// exists; `made` is told the folder as soon as it is written, then the
/// project is pinned to the requested tag when the template pinned another
/// (a Hub making a project for a version other than its own). A project
/// that fails to be pinned is made all the same, and listed.
pub fn create(
    generator: &dyn Generator,
    request: &NewProject,
    made: impl FnOnce(&Path),
) -> Result<PathBuf, String> {
    let folder = request.folder();
    if folder.exists() {
        return Err(format!("{} is there already", folder.display()));
    }
    generator.check_name(&request.name, request.dimension)?;
    let written = generator.generate(request)?;
    made(&written);
    if let EngineSource::Git { tag, .. } = &request.engine {
        pin(&written, tag).map_err(|e| {
            format!(
                "{} was made, but not pinned to {tag}: {e}",
                written.display()
            )
        })?;
    }
    Ok(written)
}

/// Rewrites the project at `folder` to engine `tag` when it is at another.
fn pin(folder: &Path, tag: &str) -> Result<(), String> {
    let manifest = engine::manifest_path(folder);
    let text = std::fs::read_to_string(&manifest)
        .map_err(|e| format!("cannot read {}: {e}", manifest.display()))?;
    let source = engine::read_manifest(&text, folder).map_err(|e| e.to_string())?;
    if source.tag() == Some(tag) {
        return Ok(());
    }
    let moved = engine::retag(&text, tag).map_err(|e| e.to_string())?;
    std::fs::write(&manifest, moved)
        .map_err(|e| format!("cannot write {}: {e}", manifest.display()))
}
