//! The game and its editor, which a plain build builds in a game's own
//! repository: the workspace's tools turn on engine features the editor
//! is built without, and the editor's stamp then refuses the game's
//! library.

use std::path::Path;
use std::process::Command;

/// What a project's `build.ron` says of its game crate; the rest is skipped.
#[derive(Debug, serde::Deserialize)]
struct Manifest {
    #[serde(default)]
    game: Option<GameCrate>,
}

#[derive(Debug, serde::Deserialize)]
struct GameCrate {
    package: String,
}

/// The engine's editor, which a game's own repository builds through a
/// launcher package depending on it.
const EDITOR: &str = "fanalor-editor";

/// The packages to build for the project at `root` when no package is
/// named: its game (its `build.ron`'s) and each launcher of the editor in
/// its workspace (a member depending on `fanalor-editor`, as a game's own
/// repository has). `None` — build the workspace, as ever — when the
/// project names no game, the workspace has no launcher, or cargo cannot
/// say.
pub(super) fn find(root: &Path) -> Option<Vec<String>> {
    let game = game_package(&root.join("build.ron"))?;
    let output = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(root)
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    from_metadata(&metadata, &game)
}

/// The game crate the build manifest at `path` names.
fn game_package(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let options =
        ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
    let manifest: Manifest = options.from_str(&text).ok()?;
    manifest.game.map(|game| game.package)
}

/// [`find`], from what `cargo metadata` answered.
fn from_metadata(metadata: &serde_json::Value, game: &str) -> Option<Vec<String>> {
    let packages = metadata["packages"].as_array()?;
    let launchers: Vec<String> = packages
        .iter()
        .filter(|p| p["name"].as_str() != Some(EDITOR))
        .filter(|p| {
            p["dependencies"].as_array().is_some_and(|dependencies| {
                dependencies
                    .iter()
                    .any(|d| d["name"].as_str() == Some(EDITOR) && d["kind"].is_null())
            })
        })
        .filter_map(|p| p["name"].as_str().map(str::to_owned))
        .collect();
    let has_game = packages.iter().any(|p| p["name"].as_str() == Some(game));
    if launchers.is_empty() || !has_game {
        return None;
    }
    Some(std::iter::once(game.to_owned()).chain(launchers).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_s_own_repository_builds_the_game_and_its_editor() {
        let metadata = serde_json::json!({"packages": [
            {"name": "my-game", "dependencies": [{"name": "fanalor-core", "kind": null}]},
            {"name": "my-game-editor", "dependencies": [
                {"name": "fanalor-editor", "kind": null},
                {"name": "fanalor-bridge", "kind": "dev"},
            ]},
            {"name": "my-game-mcp", "dependencies": [
                {"name": "fanalor-mcp", "kind": null},
                {"name": "fanalor-editor", "kind": "dev"},
            ]},
            {"name": "my-game-xtask", "dependencies": [{"name": "fanalor-build", "kind": null}]},
        ]});
        assert_eq!(
            from_metadata(&metadata, "my-game"),
            Some(vec!["my-game".to_owned(), "my-game-editor".to_owned()])
        );
        assert_eq!(from_metadata(&metadata, "no-such-game"), None);
    }

    #[test]
    fn the_engine_s_workspace_has_no_launcher_and_builds_whole() {
        let metadata = serde_json::json!({"packages": [
            {"name": "fanalor-editor", "dependencies": [{"name": "fanalor-core", "kind": null}]},
            {"name": "platformer", "dependencies": [{"name": "fanalor-core", "kind": null}]},
        ]});
        assert_eq!(from_metadata(&metadata, "platformer"), None);
        assert_eq!(game_package(Path::new("no/such/build.ron")), None);
    }
}
