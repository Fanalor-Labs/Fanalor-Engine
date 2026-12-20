//! Where the Hub keeps its files: the list of projects and the editors'
//! logs in the per-user data folder, and the builds shared per engine
//! version in the per-user cache folder.
//!
//! The data under `fanalor/` in the folder `fanalor-core` puts a game's
//! saves in (`%APPDATA%`, `$XDG_DATA_HOME`, `~/Library/Application
//! Support`); the builds under `fanalor/` in the local cache folder
//! (`%LOCALAPPDATA%`, `$XDG_CACHE_HOME`, `~/Library/Caches`) — gigabytes
//! that can be made again, which a roaming Windows profile must not copy
//! from machine to machine. [`HUB_DIR_ENV`] puts both in one folder.

use std::path::{Path, PathBuf};

use fanalor_core::saves::dir;

/// Overrides the Hub's folder, its builds included: a test, or a portable
/// Hub. Taken only when absolute, as the saves folder's override is.
pub const HUB_DIR_ENV: &str = "FANALOR_HUB_DIR";

/// The folder under the data and cache folders.
const FOLDER: &str = "fanalor";

/// The Hub's folders and the files in them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubPaths {
    root: PathBuf,
    cache: PathBuf,
}

impl HubPaths {
    /// The Hub's folders on this machine: [`HUB_DIR_ENV`] when set, else
    /// `fanalor/` in the data folder and in the cache folder (the data
    /// folder when there is no cache folder). `None` when the environment
    /// names no home at all.
    pub fn from_env() -> Option<Self> {
        let chosen = std::env::var_os(HUB_DIR_ENV)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute());
        if let Some(chosen) = chosen {
            return Some(Self::at(chosen));
        }
        let data = dir::data_dir()?.join(FOLDER);
        let cache = dir::cache_dir().map_or_else(|| data.clone(), |cache| cache.join(FOLDER));
        Some(Self::new(data, cache))
    }

    /// The Hub's list and logs under `root`, its builds under `cache`.
    pub fn new(root: impl Into<PathBuf>, cache: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            cache: cache.into(),
        }
    }

    /// Everything under `root`, the builds too.
    pub fn at(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self::new(root.clone(), root)
    }

    /// The Hub's folder: its list and its logs.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The folder its builds are under.
    pub fn cache(&self) -> &Path {
        &self.cache
    }

    /// The list of known projects.
    pub fn projects_file(&self) -> PathBuf {
        self.root.join("projects.ron")
    }

    /// The build folder every project on engine `tag` shares:
    /// `build/<tag>/` in the cache, the tag reduced to what a folder name
    /// holds.
    pub fn build_dir(&self, tag: &str) -> PathBuf {
        self.cache.join("build").join(folder_name(tag))
    }

    /// Where the editor the Hub launches for the project `name` in
    /// `folder` writes its log: `logs/<name>-<hash of folder>.log`, so two
    /// projects of one name keep a log each.
    pub fn editor_log(&self, folder: &Path, name: &str) -> PathBuf {
        let hash = fnv1a(folder.to_string_lossy().as_bytes());
        self.root
            .join("logs")
            .join(format!("{}-{:08x}.log", folder_name(name), hash as u32))
    }
}

/// FNV-1a over `bytes`: a hash that stays the same from one build of the
/// Hub to the next, as a file name must.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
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
    fn builds_go_to_the_cache_and_2_projects_of_1_name_log_apart() {
        let paths = HubPaths::new("/data/fanalor", "/cache/fanalor");
        assert_eq!(
            paths.build_dir("v0.6.0"),
            Path::new("/cache/fanalor/build/v0.6.0")
        );
        assert_eq!(
            paths.projects_file(),
            Path::new("/data/fanalor/projects.ron")
        );
        let a = paths.editor_log(Path::new("/a/game"), "My Game");
        let b = paths.editor_log(Path::new("/b/game"), "My Game");
        assert_ne!(a, b);
        assert!(a.starts_with("/data/fanalor/logs"));
        assert_eq!(a, paths.editor_log(Path::new("/a/game"), "My Game"));
    }

    #[test]
    fn a_tag_with_2_separators_or_dots_alone_stays_one_segment() {
        assert_eq!(folder_name("release/v0.6\\0"), "release_v0.6_0");
        assert_eq!(folder_name(".."), "_");
        assert_eq!(folder_name(""), "_");
        assert_eq!(folder_name("My Game"), "My_Game");
    }
}
