//! Where a game's sources are and how to build them, from cargo itself.

use std::path::{Path, PathBuf};
use std::process::Command;

use fanalor_core::game::builder::cargo;

/// What rebuilding a game takes: the folder to watch and the build to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GameSource {
    /// The game crate's own folder.
    pub dir: PathBuf,
    /// Where the build runs: the workspace `build.ron` is in.
    pub workspace: PathBuf,
    /// `cargo` arguments that build the game's library.
    pub build: Vec<String>,
}

/// The source of `package` in the workspace at `project`, asking
/// `cargo metadata` where it lives.
pub(crate) fn locate(project: &Path, package: &str) -> Result<GameSource, String> {
    let output = Command::new(cargo())
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(project)
        .output()
        .map_err(|e| format!("cannot run cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("cannot read cargo metadata: {e}"))?;
    let exe = std::env::current_exe().map_err(|e| format!("cannot find this editor: {e}"))?;
    from_metadata(&metadata, package, project, &exe)
}

/// The workspace's packages that build an editor: this crate, and each
/// that depends on it.
fn editors(packages: &[serde_json::Value]) -> Vec<&str> {
    let editor = env!("CARGO_PKG_NAME");
    packages
        .iter()
        .filter(|p| {
            p["name"].as_str() == Some(editor)
                || p["dependencies"].as_array().is_some_and(|dependencies| {
                    dependencies
                        .iter()
                        .any(|d| d["name"].as_str() == Some(editor) && d["kind"].is_null())
                })
        })
        .filter_map(|p| p["name"].as_str())
        .collect()
}

/// [`locate`], from what `cargo metadata` answered.
fn from_metadata(
    metadata: &serde_json::Value,
    package: &str,
    project: &Path,
    exe: &Path,
) -> Result<GameSource, String> {
    let packages = metadata["packages"]
        .as_array()
        .ok_or("cargo metadata lists no packages")?;
    let manifest = |name: &str| {
        packages
            .iter()
            .find(|p| p["name"].as_str() == Some(name))
            .and_then(|p| p["manifest_path"].as_str())
            .map(PathBuf::from)
    };
    let game =
        manifest(package).ok_or_else(|| format!("no package {package} in this workspace"))?;
    let dir = game
        .parent()
        .map(Path::to_path_buf)
        .ok_or("the game's manifest is in no folder")?;
    // Built with the editor when the editor is in the same workspace, so
    // every dependency resolves the features the running editor was built
    // with — or the stamp would refuse the result. The editor is this
    // crate, or in a game's own repository the launcher depending on it
    // (`editor/`, whose `main` is `fanalor_editor::main`).
    //
    // Libraries only (`--lib`): every package named still takes part in
    // resolving features, so the game's library is the one built with
    // the editor, but no executable is made — the running editor's is
    // one, and Windows refuses to replace it (#244). Cargo refuses
    // `--lib` only when none of the packages has a library, and the
    // game always has one.
    let mut build = vec![
        "build".to_owned(),
        "--lib".to_owned(),
        "--package".to_owned(),
        package.to_owned(),
    ];
    for editor in editors(packages) {
        build.extend(["--package".to_owned(), editor.to_owned()]);
    }
    let (target, profile) = super::target::target_of(exe)?;
    build.push("--target-dir".to_owned());
    build.push(target.to_string_lossy().into_owned());
    build.extend(profile);
    // The artifacts on stdout, to check the library is the one loaded; the
    // errors rendered on stderr as ever.
    build.push("--message-format=json-render-diagnostics".to_owned());
    Ok(GameSource {
        dir,
        workspace: project.to_path_buf(),
        build,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An editor as `cargo build` leaves it: `<target>/debug/<exe>`.
    const EXE: &str = "/t/debug/my-game-editor";

    #[test]
    fn the_game_is_built_with_the_editor_when_they_share_a_workspace() {
        let metadata = serde_json::json!({
            "packages": [
                {"name": "my-game", "manifest_path": "/w/games/my-game/Cargo.toml"},
                {"name": "fanalor-editor", "manifest_path": "/w/crates/fanalor-editor/Cargo.toml"},
            ]
        });
        let source =
            from_metadata(&metadata, "my-game", Path::new("/w"), Path::new(EXE)).expect("found");

        assert_eq!(source.dir, PathBuf::from("/w/games/my-game"));
        assert!(source
            .build
            .windows(2)
            .any(|w| w == ["--package", "fanalor-editor"]));
        assert!(source
            .build
            .windows(2)
            .any(|w| w == ["--package", "my-game"]));
        // Their libraries only: the running editor's executable is left
        // alone, which Windows will not let a build replace (#244).
        assert!(source.build.contains(&"--lib".to_owned()), "{source:?}");
    }

    #[test]
    fn in_a_game_s_own_repository_the_game_is_built_with_its_editor_launcher() {
        let metadata = serde_json::json!({
            "packages": [
                {"name": "my-game", "manifest_path": "/g/game/Cargo.toml", "dependencies": [
                    {"name": "fanalor-core", "kind": null},
                ]},
                {"name": "my-game-editor", "manifest_path": "/g/editor/Cargo.toml", "dependencies": [
                    {"name": "fanalor-editor", "kind": null},
                    {"name": "fanalor-bridge", "kind": "dev"},
                ]},
                {"name": "my-game-mcp", "manifest_path": "/g/mcp/Cargo.toml", "dependencies": [
                    {"name": "fanalor-mcp", "kind": null},
                    {"name": "fanalor-editor", "kind": "dev"},
                ]},
            ]
        });
        let source =
            from_metadata(&metadata, "my-game", Path::new("/g"), Path::new(EXE)).expect("found");
        // Both packages, for their features, and only their libraries: the
        // launcher has none, so nothing of it is built — not the running
        // editor's executable, which Windows will not let a build replace
        // (#244).
        assert_eq!(
            source.build[..6],
            [
                "build",
                "--lib",
                "--package",
                "my-game",
                "--package",
                "my-game-editor"
            ],
            "{source:?}"
        );
        assert!(
            !source.build.iter().any(|a| a == "my-game-mcp"),
            "a dev-dependency builds no editor"
        );
        // Into the editor's own target folder, whatever the environment
        // says: the library is loaded from beside the editor.
        assert!(
            source.build.windows(2).any(|w| w == ["--target-dir", "/t"]),
            "{source:?}"
        );
        assert!(source
            .build
            .contains(&"--message-format=json-render-diagnostics".to_owned()));
    }

    #[test]
    fn a_game_alone_in_its_workspace_is_built_alone_and_a_missing_one_said() {
        let metadata = serde_json::json!({
            "packages": [{"name": "my-game", "manifest_path": "/g/Cargo.toml"}]
        });
        let source =
            from_metadata(&metadata, "my-game", Path::new("/g"), Path::new(EXE)).expect("found");
        assert!(!source.build.iter().any(|a| a == "fanalor-editor"));
        assert!(source.build.contains(&"--lib".to_owned()), "{source:?}");
        assert!(from_metadata(&metadata, "other", Path::new("/g"), Path::new(EXE)).is_err());
    }

    #[test]
    fn this_workspace_knows_where_the_platformer_is() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let source = locate(&root, "platformer").expect("cargo metadata answers");
        assert!(source.dir.ends_with("games/platformer"), "{source:?}");
    }
}
