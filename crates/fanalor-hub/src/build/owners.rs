//! Which project last built each workspace member's name into a shared
//! build folder.
//!
//! Cargo names a member's compiled files by its package, its version and
//! its path inside the workspace — not by the workspace — and decides
//! they are fresh by comparing file times. Two projects with a member of
//! one name (the same game made twice, a second clone, every project's
//! `xtask`) would hand each other their builds: measured, a project whose
//! sources were older than the other's build got the other's binary. So
//! each build folder records, per member name, the project that built it
//! there, and a project about to build a name another project owns first
//! cleans it (`cargo clean -p`), then claims it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The record's file in a build folder.
const FILE: &str = "owners.ron";

/// The record of one build folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owners {
    file: PathBuf,
    /// `None` when there is no readable record: every name is then
    /// someone else's, since what built the folder is unknown.
    owners: Option<BTreeMap<String, PathBuf>>,
}

#[derive(Debug, Serialize, Deserialize)]
struct OwnersFile {
    version: u32,
    #[serde(default)]
    owners: BTreeMap<String, PathBuf>,
}

impl Owners {
    /// The record of the build folder `build`.
    pub fn load(build: &Path) -> Self {
        let file = build.join(FILE);
        let owners = match std::fs::read_to_string(&file) {
            Ok(text) => match ron::from_str::<OwnersFile>(&text) {
                Ok(read) => Some(read.owners),
                Err(e) => {
                    log::warn!("{}: {e}; every member is rebuilt", file.display());
                    None
                }
            },
            // A folder never built in: nothing to hand over.
            Err(_) if !build.exists() => Some(BTreeMap::new()),
            Err(_) => None,
        };
        Self { file, owners }
    }

    /// The names among `members` the folder holds for a project other
    /// than `project`, or for one it cannot tell: the ones to clean.
    pub fn foreign(&self, members: &[String], project: &Path) -> Vec<String> {
        members
            .iter()
            .filter(|name| match &self.owners {
                Some(owners) => owners
                    .get(name.as_str())
                    .is_some_and(|owner| !crate::projects::same_folder(owner, project)),
                None => true,
            })
            .cloned()
            .collect()
    }

    /// Records `project` as the owner of `members`.
    pub fn claim(&mut self, members: &[String], project: &Path) {
        let owners = self.owners.get_or_insert_with(BTreeMap::new);
        for name in members {
            owners.insert(name.clone(), project.to_owned());
        }
    }

    /// Writes the record into its build folder.
    pub fn save(&self) -> Result<(), String> {
        let file = OwnersFile {
            version: 1,
            owners: self.owners.clone().unwrap_or_default(),
        };
        let text = ron::ser::to_string_pretty(&file, ron::ser::PrettyConfig::default())
            .map_err(|e| e.to_string())?;
        if let Some(folder) = self.file.parent() {
            std::fs::create_dir_all(folder)
                .map_err(|e| format!("cannot create {}: {e}", folder.display()))?;
        }
        std::fs::write(&self.file, text)
            .map_err(|e| format!("cannot write {}: {e}", self.file.display()))
    }
}
