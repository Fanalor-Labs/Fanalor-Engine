//! Where the game tasks run, and the build manifest they take when none
//! is named.

use std::path::{Path, PathBuf};

use fanalor_player::{Manifest, MANIFEST_FILE};

/// A workspace the tasks run in: its root, where cargo builds and `dist/`
/// is written, and its build manifest — `build.ron` at the root in the
/// engine's repository, `game/build.ron` in a game's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    root: PathBuf,
    manifest: PathBuf,
}

impl Workspace {
    /// The workspace at `root`, its manifest `root/build.ron`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            manifest: root.join(MANIFEST_FILE),
            root,
        }
    }

    /// The same workspace, its manifest `manifest` — `dist` and `pack`
    /// package it when none is named, `pack-atlas` writes its hints
    /// against its asset root, `migrate` migrates that root too.
    pub fn with_manifest(mut self, manifest: impl Into<PathBuf>) -> Self {
        self.manifest = manifest.into();
        self
    }

    /// The workspace's root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The build manifest the tasks take when none is named.
    pub fn manifest(&self) -> &Path {
        &self.manifest
    }

    /// The asset root [`manifest`](Self::manifest) names, beside it.
    pub fn asset_root(&self) -> Result<PathBuf, String> {
        let manifest = Manifest::load(&self.manifest)
            .map_err(|e| format!("{}: {e}", self.manifest.display()))?;
        let dir = self.manifest.parent().unwrap_or(&self.root);
        Ok(manifest.asset_root(dir))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_is_the_root_s_unless_named_and_its_assets_are_beside_it() {
        let dir = fanalor_testkit::Scratch::new("fanalor-build-workspace");
        let engine = Workspace::new(dir.to_path_buf());
        assert_eq!(engine.manifest(), dir.join("build.ron"));
        assert!(engine.asset_root().is_err(), "no build.ron there");

        std::fs::create_dir_all(dir.join("game")).expect("game folder");
        std::fs::write(
            dir.join("game/build.ron"),
            r#"(version: 1, name: "G", assets: "content", game: (package: "g"))"#,
        )
        .expect("manifest");
        let game = Workspace::new(dir.to_path_buf()).with_manifest(dir.join("game/build.ron"));
        assert_eq!(game.root(), &*dir);
        assert_eq!(game.asset_root(), Ok(dir.join("game/content")));
    }
}
