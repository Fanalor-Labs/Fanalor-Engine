//! Where the Hub keeps its files: the list of projects, the builds shared
//! per engine version, and the editors' logs.
//!
//! Under `fanalor/` in the per-user data folder `fanalor-core` puts a
//! game's saves in (`%APPDATA%`, `$XDG_DATA_HOME`, `~/Library/Application
//! Support`), or wherever [`HUB_DIR_ENV`] says.

use std::path::{Path, PathBuf};

use fanalor_core::saves::dir;

/// Overrides the Hub's folder: a test, or a portable Hub. Taken only when
/// absolute, as the saves folder's override is.
pub const HUB_DIR_ENV: &str = "FANALOR_HUB_DIR";

/// The folder under the data folder.
const FOLDER: &str = "fanalor";

/// The Hub's folder and the files in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubPaths {
    root: PathBuf,
}

impl HubPaths {
    /// The Hub's folder on this machine: [`HUB_DIR_ENV`] when set, else
    /// `fanalor/` in the data folder. `None` when the environment names no
    /// home at all.
    pub fn from_env() -> Option<Self> {
        let chosen = std::env::var_os(HUB_DIR_ENV)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute());
        chosen
            .or_else(|| dir::data_dir().map(|data| data.join(FOLDER)))
            .map(Self::at)
    }

    /// The Hub's files under `root`.
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The Hub's folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The list of known projects.
    pub fn projects_file(&self) -> PathBuf {
        self.root.join("projects.ron")
    }

    /// The build folder every project on engine `tag` shares:
    /// `build/<tag>/`, the tag reduced to what a folder name holds.
    pub fn build_dir(&self, tag: &str) -> PathBuf {
        self.root.join("build").join(folder_name(tag))
    }

    /// Where the editor the Hub launches for `project` writes its log.
    pub fn editor_log(&self, project: &str) -> PathBuf {
        self.root
            .join("logs")
            .join(format!("{}.log", folder_name(project)))
    }
}

/// `name` as one path segment: letters, digits, `.`, `-` and `_` kept,
/// anything else (a `/` in a tag, a space) an `_`; `..` and an empty name
/// become `_` so the segment never leaves its folder.
pub fn folder_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if kept.chars().all(|c| c == '.') {
        "_".to_owned()
    } else {
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_builds_in_its_own_folder_under_build() {
        let paths = HubPaths::at("/data/fanalor");
        assert_eq!(
            paths.build_dir("v0.6.0"),
            Path::new("/data/fanalor/build/v0.6.0")
        );
        assert_ne!(paths.build_dir("v0.6.0"), paths.build_dir("v0.6.1"));
        assert_eq!(
            paths.projects_file(),
            Path::new("/data/fanalor/projects.ron")
        );
    }

    #[test]
    fn a_tag_with_2_separators_or_dots_alone_stays_one_segment() {
        assert_eq!(folder_name("release/v0.6\\0"), "release_v0.6_0");
        assert_eq!(folder_name(".."), "_");
        assert_eq!(folder_name(""), "_");
        assert_eq!(folder_name("My Game"), "My_Game");
    }
}
