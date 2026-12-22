//! What the forms hold while they are open.

use std::path::{Path, PathBuf};

use crate::generator::{check_title, package_name, Dimension, Generator};

/// The form open over the list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Dialog {
    /// None.
    #[default]
    None,
    /// New project.
    New(NewForm),
    /// Add existing.
    Add(AddForm),
    /// Upgrade engine.
    Upgrade(UpgradeForm),
}

/// The New project form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewForm {
    /// The game's name as typed, its title (`Mi Juego`); its package name
    /// is made from it ([`NewForm::package`]).
    pub name: String,
    /// The package field under Advanced: made from the name until the
    /// user types in it.
    pub package: String,
    /// Whether the user typed the package; cleared, it follows the name
    /// again.
    pub package_typed: bool,
    /// 3D defaults rather than 2D.
    pub three_d: bool,
    /// The folder it is made in.
    pub parent: String,
    /// The engine tag.
    pub tag: String,
    /// Built from an engine checkout instead of a tag.
    pub local_engine: bool,
    /// That checkout's folder.
    pub engine_path: String,
    /// Why the last Create was refused.
    pub error: Option<String>,
    /// The name, typed package and kind last checked, and what the check
    /// said: the template's check reads the engine's lock, so it runs
    /// when they change, not every frame.
    checked: Option<(Checked, Result<String, String>)>,
}

impl NewForm {
    /// The form, its parent folder `parent` and its tag `tag`.
    pub fn new(parent: &Path, tag: &str) -> Self {
        Self {
            name: String::new(),
            package: String::new(),
            package_typed: false,
            three_d: false,
            parent: parent.display().to_string(),
            tag: tag.to_owned(),
            local_engine: false,
            engine_path: String::new(),
            error: None,
            checked: None,
        }
    }

    /// The defaults the project starts from.
    pub fn dimension(&self) -> Dimension {
        if self.three_d {
            Dimension::D3
        } else {
            Dimension::D2
        }
    }

    /// The package the user typed, when they did and it is not empty.
    pub fn typed_package(&self) -> Option<&str> {
        (self.package_typed && !self.package.trim().is_empty()).then_some(self.package.as_str())
    }

    /// The package: the one typed, or the one the name makes (`feudo` for
    /// `Feudo`), which the Package field then shows; or exactly why it
    /// cannot be one, as `generator` says ([`check_title`]). Checked again
    /// only when the name, the typed package or the kind changed.
    pub fn package(&mut self, generator: &dyn Generator) -> Result<String, String> {
        if self.typed_package().is_none() {
            self.package_typed = false;
            self.package = package_name(&self.name);
        }
        let now = Checked {
            name: self.name.clone(),
            typed: self.typed_package().map(str::to_owned),
            three_d: self.three_d,
        };
        if let Some((_, result)) = self.checked.as_ref().filter(|(then, _)| *then == now) {
            return result.clone();
        }
        let result = check_title(
            generator,
            &self.name,
            now.typed.as_deref(),
            self.dimension(),
        );
        self.checked = Some((now, result.clone()));
        result
    }
}

/// What a New project form's check was of.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Checked {
    name: String,
    typed: Option<String>,
    three_d: bool,
}

/// The Add existing form.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AddForm {
    /// The folder typed.
    pub folder: String,
    /// Why the last Add was refused.
    pub error: Option<String>,
}

/// The Upgrade engine form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpgradeForm {
    /// The project.
    pub project: PathBuf,
    /// Its name, for the title.
    pub name: String,
    /// The tag it is at.
    pub from: String,
    /// The tag chosen or typed.
    pub tag: String,
    /// The engine's repository, its versions read from.
    pub url: Option<String>,
    /// Whether the project is in a git repository.
    pub in_git: bool,
    /// Whether the user agreed to upgrade it outside git, backed up.
    pub without_git: bool,
    /// Why the last Upgrade was refused.
    pub error: Option<String>,
}

/// Where a new project goes by default: beside the most recently opened
/// project, or in the home folder.
pub fn default_parent(recent: Option<&Path>) -> PathBuf {
    if let Some(parent) = recent.and_then(Path::parent) {
        return parent.to_owned();
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    home.map_or_else(|| PathBuf::from("."), PathBuf::from)
}
