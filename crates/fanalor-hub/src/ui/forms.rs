//! What the forms hold while they are open.

use std::path::{Path, PathBuf};

use crate::generator::{check_title, Dimension, Generator};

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
    /// The name and kind last checked, and what the check said: the
    /// template's check reads the engine's lock, so it runs when they
    /// change, not every frame.
    checked: Option<(String, bool, Result<String, String>)>,
}

impl NewForm {
    /// The form, its parent folder `parent` and its tag `tag`.
    pub fn new(parent: &Path, tag: &str) -> Self {
        Self {
            name: String::new(),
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

    /// The package name the typed name makes (`feudo` for `Feudo`), or
    /// exactly why it cannot be one, as `generator` says
    /// ([`check_title`]). Checked again only when the name or the kind
    /// changed.
    pub fn package(&mut self, generator: &dyn Generator) -> Result<String, String> {
        let current =
            |(name, three_d, _): &(String, bool, _)| *name == self.name && *three_d == self.three_d;
        if let Some(checked) = self.checked.as_ref().filter(|c| current(c)) {
            return checked.2.clone();
        }
        let result = check_title(generator, &self.name, self.dimension());
        self.checked = Some((self.name.clone(), self.three_d, result.clone()));
        result
    }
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
