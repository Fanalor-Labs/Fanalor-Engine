//! Making a new project: stage 184's standalone template, called as a
//! library function — not `cargo xtask new-game` as a process — so the Hub
//! needs no engine checkout to make one.
//!
//! The one place the Hub meets 184's generator. The window and the jobs
//! see only [`Generator`], so a test gives them a stand-in, and wiring a
//! change of 184's API touches this file alone.

mod package_name;

use std::path::{Path, PathBuf};

pub use package_name::{check_title, given_title, package_name};

pub use fanalor_build::new_game::standalone::engines;
use fanalor_build::new_game::standalone::{self, Engine};
use fanalor_build::new_game::Names;

use crate::engine::EngineSource;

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
    /// What its window and build are called, as typed (`Mi Juego`): `new-game
    /// --title`. `None` makes it from the name, as `new-game` does (`My Game`).
    pub title: Option<String>,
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

    /// Whether `request`'s names — its package and its title — are ones
    /// the template takes, with the reason when not. By default only the
    /// package, by [`Generator::check_name`].
    fn check_request(&self, request: &NewProject) -> Result<(), String> {
        self.check_name(&request.name, request.dimension)
    }

    /// Whether a project made on `engine` is one that engine reads, with
    /// what to use instead when not. By default any engine.
    fn check_engine(&self, engine: &EngineSource) -> Result<(), String> {
        let _ = engine;
        Ok(())
    }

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

    fn check_request(&self, request: &NewProject) -> Result<(), String> {
        let names = Names::new(&request.name, request.title.as_deref())?;
        standalone::refuses(&names, template_dimension(request.dimension))
    }

    fn check_engine(&self, engine: &EngineSource) -> Result<(), String> {
        standalone::refuses_engine(&template_engine(engine))
    }

    fn generate(&self, request: &NewProject) -> Result<PathBuf, String> {
        let names = Names::new(&request.name, request.title.as_deref())?;
        standalone::create(
            &request.folder(),
            &names,
            template_dimension(request.dimension),
            &template_engine(&request.engine),
        )
    }
}

/// The template's engine for the Hub's.
fn template_engine(engine: &EngineSource) -> Engine {
    match engine {
        EngineSource::Git { url, tag } => Engine::Git {
            url: url.clone(),
            tag: tag.clone(),
        },
        EngineSource::Path(root) => Engine::Path(root.clone()),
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
/// exists; `made` is told the folder once it is written. The template
/// writes the requested tag or path itself, so nothing is rewritten after.
/// A project the generator fails part-way through is removed — the folder
/// did not exist before, so all of it is the generator's — and a retry
/// with the same name is not refused for a half-written folder.
pub fn create(
    generator: &dyn Generator,
    request: &NewProject,
    made: impl FnOnce(&Path),
) -> Result<PathBuf, String> {
    let folder = request.folder();
    if folder.exists() {
        return Err(format!("{} is there already", folder.display()));
    }
    generator.check_request(request)?;
    match generator.generate(request) {
        Ok(written) => {
            made(&written);
            Ok(written)
        }
        Err(e) => Err(remove_half_written(&folder, e)),
    }
}

/// `error`, after `folder` — written part-way by a failed generator — is
/// removed; the error names the folder when it cannot be.
fn remove_half_written(folder: &Path, error: String) -> String {
    if !folder.exists() {
        return error;
    }
    match std::fs::remove_dir_all(folder) {
        Ok(()) => {
            log::info!("removed the half-written {}", folder.display());
            error
        }
        Err(e) => format!(
            "{error} (and {} is left half-written: {e}; remove it before trying again)",
            folder.display()
        ),
    }
}

#[cfg(test)]
mod tests {
    use fanalor_testkit::Scratch;

    use super::*;

    /// Writes one file, then fails, as a template failing part-way does.
    struct FailsPartWay;

    impl Generator for FailsPartWay {
        fn check_name(&self, _: &str, _: Dimension) -> Result<(), String> {
            Ok(())
        }

        fn generate(&self, request: &NewProject) -> Result<PathBuf, String> {
            std::fs::create_dir_all(request.folder()).expect("folder");
            std::fs::write(request.folder().join("Cargo.toml"), "[workspace]\n").expect("write");
            Err("the template stopped".to_owned())
        }
    }

    #[test]
    fn a_project_failed_part_way_is_removed_so_the_same_name_can_be_retried() {
        let dir = Scratch::new("hub-generator-half-written");
        let request = NewProject {
            name: "my-game".to_owned(),
            title: None,
            dimension: Dimension::D2,
            parent: dir.path().to_owned(),
            engine: EngineSource::Path(dir.path().join("engine")),
        };
        let mut told = false;
        let error = create(&FailsPartWay, &request, |_| told = true).expect_err("fails");
        assert_eq!(error, "the template stopped");
        assert!(!told, "a failed project is not announced");
        assert!(
            !request.folder().exists(),
            "the half-written folder is gone"
        );
        let again = create(&FailsPartWay, &request, |_| {}).expect_err("fails again");
        assert_eq!(again, "the template stopped", "not refused as being there");
    }
}
