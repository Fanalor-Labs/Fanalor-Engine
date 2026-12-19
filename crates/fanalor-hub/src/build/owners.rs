//! Which project's build of each local package a shared build folder
//! holds, checked against the folder itself.
//!
//! Cargo names a path package's compiled files by its name, its version
//! and its path inside the workspace — not by the workspace — and decides
//! they are fresh by comparing file times. Two projects with a package of
//! one name (the same game made twice, a second clone, a template's
//! `xtask`) would hand each other their builds: measured, a project whose
//! sources were older than the other's build got the other's binary.
//!
//! So each build folder records, per package name, the project the Hub
//! last built it for and the stamp of every file of cargo's fingerprints
//! for it as that build left them ([`Units`]). Before a build, a name is
//! someone else's when its files are there and the record does not say
//! they are this project's *as they are now*: any build the Hub did not
//! see — an editor's hot reload, an AI client's `cargo test`, a terminal —
//! changes the stamps, so the Hub never trusts the record over the
//! folder. Someone else's names are cleaned (`cargo clean -p`) before the
//! build and claimed after it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// The record's file in a build folder.
const FILE: &str = "owners.ron";

/// The record's format version.
const VERSION: u32 = 2;

/// When a file was last written and how long it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Stamp {
    /// Seconds since 1970.
    pub seconds: u64,
    /// And nanoseconds.
    pub nanos: u32,
    /// Its length in bytes.
    pub len: u64,
}

impl Stamp {
    /// Whether it was written after `time`.
    pub fn after(&self, time: SystemTime) -> bool {
        let time = time.duration_since(UNIX_EPOCH).unwrap_or_default();
        (self.seconds, self.nanos) > (time.as_secs(), time.subsec_nanos())
    }
}

/// The fingerprint files cargo keeps for one package name in a build
/// folder, each with its [`Stamp`], by path inside the folder.
pub type Units = BTreeMap<String, Stamp>;

/// One name's entry in the record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Owned {
    project: PathBuf,
    #[serde(default)]
    units: Units,
}

#[derive(Debug, Serialize, Deserialize)]
struct OwnersFile {
    version: u32,
    #[serde(default)]
    owners: BTreeMap<String, Owned>,
}

/// The record of one build folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owners {
    build: PathBuf,
    owners: BTreeMap<String, Owned>,
}

impl Owners {
    /// The record of the build folder `build`; an unreadable or older one
    /// is an empty record, under which every name found built is someone
    /// else's.
    pub fn load(build: &Path) -> Self {
        let file = build.join(FILE);
        let owners = match std::fs::read_to_string(&file) {
            Ok(text) => match ron::from_str::<OwnersFile>(&text) {
                Ok(read) if read.version == VERSION => read.owners,
                Ok(_) => BTreeMap::new(),
                Err(e) => {
                    log::warn!(
                        "{}: {e}; every package found built is rebuilt",
                        file.display()
                    );
                    BTreeMap::new()
                }
            },
            Err(_) => BTreeMap::new(),
        };
        Self {
            build: build.to_owned(),
            owners,
        }
    }

    /// The names among `names` the folder holds a build of that is not
    /// `project`'s as the record has it: the ones to clean.
    pub fn foreign(&self, names: &[String], project: &Path) -> Vec<String> {
        names
            .iter()
            .filter(|name| {
                let units = units(&self.build, name);
                !units.is_empty()
                    && !self.owners.get(name.as_str()).is_some_and(|owned| {
                        crate::projects::same_folder(&owned.project, project)
                            && owned.units == units
                    })
            })
            .cloned()
            .collect()
    }

    /// Records `names` as `project`'s, as the folder holds them now — but
    /// for a name with a file written after `ended`, the end of
    /// `project`'s build: another build wrote it since, so it is left
    /// unclaimed and is someone else's next time.
    pub fn claim(&mut self, names: &[String], project: &Path, ended: SystemTime) {
        for name in names {
            let units = units(&self.build, name);
            if units.values().any(|stamp| stamp.after(ended)) {
                self.owners.remove(name);
            } else {
                self.owners.insert(
                    name.clone(),
                    Owned {
                        project: project.to_owned(),
                        units,
                    },
                );
            }
        }
    }

    /// Writes the record into its build folder.
    pub fn save(&self) -> Result<(), String> {
        let file = OwnersFile {
            version: VERSION,
            owners: self.owners.clone(),
        };
        let text = ron::ser::to_string_pretty(&file, ron::ser::PrettyConfig::default())
            .map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&self.build)
            .map_err(|e| format!("cannot create {}: {e}", self.build.display()))?;
        let path = self.build.join(FILE);
        let partial = self
            .build
            .join(format!("{FILE}.{}.partial", std::process::id()));
        std::fs::write(&partial, text)
            .map_err(|e| format!("cannot write {}: {e}", partial.display()))?;
        std::fs::rename(&partial, &path)
            .map_err(|e| format!("cannot write {}: {e}", path.display()))
    }
}

/// The fingerprint files of package `name` in the build folder `build`,
/// stamped. Cargo keeps them per unit in `<profile>/build/<name>/<hash>/
/// fingerprint/` (cargo 1.91's build-dir layout) or
/// `<profile>/.fingerprint/<name>-<hash>/` (the layout before it); a
/// profile folder is directly under `build`, or under a target triple's.
pub fn units(build: &Path, name: &str) -> Units {
    let mut found = Units::new();
    for profile in subfolders(build).chain(subfolders(build).flat_map(|d| subfolders(&d))) {
        for unit in subfolders(&profile.join("build").join(name)) {
            stamp_files(build, &unit.join("fingerprint"), &mut found);
        }
        for unit in subfolders(&profile.join(".fingerprint")) {
            if is_unit_of(&unit, name) {
                stamp_files(build, &unit, &mut found);
            }
        }
    }
    found
}

/// Whether the folder `unit` is `<name>-<hash>`, the hash all hex digits:
/// `my-game-<hash>` is not a unit of `my`.
fn is_unit_of(unit: &Path, name: &str) -> bool {
    unit.file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix(name))
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|hash| !hash.is_empty() && hash.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn subfolders(folder: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_dir()))
        .map(|entry| entry.path())
}

fn stamp_files(build: &Path, folder: &Path, found: &mut Units) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let since = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .unwrap_or_default();
        let path = entry.path();
        let key = path
            .strip_prefix(build)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        found.insert(
            key,
            Stamp {
                seconds: since.as_secs(),
                nanos: since.subsec_nanos(),
                len: meta.len(),
            },
        );
    }
}
