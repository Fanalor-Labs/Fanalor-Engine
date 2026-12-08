//! The dedicated server half of `dist`: a game whose manifest names its
//! server (`game: (…, server: "…")`) ships it too, built natively in
//! release, beside its own copy of the assets.
//!
//! ```text
//! dist/<name>-server/
//!   <name>-server   the server binary, run with no arguments
//!   assets/         the game's assets, where it finds them by default
//!   build.ron       the manifest, the mark of a previous build
//! ```
//!
//! Beside a web build as well as a native one: a browser cannot host, so
//! the players of a web build join a server like this over WebSocket. Its
//! own folder, not the game's: a server is deployed to another machine,
//! and the player's folder stays what someone double-clicks.

use std::path::{Path, PathBuf};
use std::process::Command;

use fanalor_player::MANIFEST_FILE;

use crate::dist::{shipped, Plan, SHIPPED_ASSETS};
use crate::files::{copy_tree, prepare_build_dir};

/// Where the server lands and what it is built from.
#[derive(Debug, PartialEq)]
pub struct ServerPlan {
    /// `<out>/<name>-server`.
    pub folder: PathBuf,
    /// `<folder>/<name>-server<exe suffix>`.
    pub executable: PathBuf,
    /// What `cargo build --release` is given: the game's server bin.
    pub cargo_args: Vec<String>,
    /// Where that build leaves it, under `target/release`.
    pub built: PathBuf,
}

/// Lays out the server of `plan` under `out`; `None` for a build with no
/// server.
pub fn plan(plan: &Plan, out: &Path) -> Option<ServerPlan> {
    let game = plan.manifest.game.as_ref()?;
    let cargo_args = game.server_cargo_args()?;
    let server = game.server.as_deref()?;
    let suffix = std::env::consts::EXE_SUFFIX;
    let name = format!("{}-server", plan.manifest.file_name());
    let folder = out.join(&name);
    Some(ServerPlan {
        executable: folder.join(format!("{name}{suffix}")),
        folder,
        cargo_args,
        built: PathBuf::from(format!("{server}{suffix}")),
    })
}

/// Builds the server and writes the folder `server` describes.
pub fn run(plan: &Plan, server: &ServerPlan, workspace: &Path) -> Result<(), String> {
    let built = build(server, workspace)?;
    package(plan, server, &built)
}

/// Builds the server in release; where cargo left it.
fn build(server: &ServerPlan, workspace: &Path) -> Result<PathBuf, String> {
    println!("building {} (release)…", server.built.display());
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(cargo)
        .current_dir(workspace)
        .args(["build", "--release"])
        .args(&server.cargo_args)
        .status()
        .map_err(|e| format!("could not run cargo: {e}"))?;
    if !status.success() {
        return Err(format!("the server's release build failed ({status})"));
    }
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace.join("target"));
    Ok(target.join("release").join(&server.built))
}

/// Writes the folder `server` describes around the binary at `built`:
/// the binary, the game's assets and the manifest that ships.
fn package(plan: &Plan, server: &ServerPlan, built: &Path) -> Result<(), String> {
    prepare_build_dir(&server.folder, MANIFEST_FILE).map_err(|e| e.to_string())?;
    std::fs::copy(built, &server.executable)
        .map_err(|e| format!("could not copy {}: {e}", built.display()))?;
    let copied = copy_tree(&plan.assets, &server.folder.join(SHIPPED_ASSETS))
        .map_err(|e| format!("could not copy the assets: {e}"))?;
    let text = shipped(&plan.manifest)
        .to_ron()
        .map_err(|e| e.to_string())?;
    std::fs::write(server.folder.join(MANIFEST_FILE), text)
        .map_err(|e| format!("could not write the manifest: {e}"))?;
    println!(
        "{}'s server → {} ({copied} asset files)",
        plan.manifest.name,
        server.folder.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dist;

    fn workspace() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn a_game_with_a_server_ships_it_in_a_folder_of_its_own() {
        let native = dist::plan(
            &workspace().join("games/courtyard/build.ron"),
            Path::new("out"),
        )
        .expect("the courtyard's build.ron plans");
        let server = plan(&native, Path::new("out")).expect("the courtyard has a server");
        let suffix = std::env::consts::EXE_SUFFIX;
        assert_eq!(server.folder, Path::new("out").join("Courtyard-server"));
        assert_eq!(
            server.executable,
            server.folder.join(format!("Courtyard-server{suffix}"))
        );
        assert_eq!(
            server.cargo_args,
            ["--package", "courtyard", "--bin", "courtyard-server"]
        );
        assert_eq!(
            server.built,
            PathBuf::from(format!("courtyard-server{suffix}"))
        );
        // The game itself is still the game's binary.
        assert_eq!(native.cargo_args, ["--package", "courtyard"]);
    }

    #[test]
    fn the_arena_ships_its_server_too() {
        let native = dist::plan(&workspace().join("games/arena/build.ron"), Path::new("out"))
            .expect("the arena's build.ron plans");
        let server = plan(&native, Path::new("out")).expect("the arena has a server");
        assert_eq!(
            server.cargo_args,
            ["--package", "arena", "--bin", "arena-server"]
        );
    }

    /// A game with a server and one asset, in a scratch folder.
    fn scratch_game() -> (fanalor_testkit::Scratch, Plan, ServerPlan) {
        let dir = fanalor_testkit::Scratch::new("fanalor-server-dist");
        std::fs::create_dir_all(dir.join("assets/scenes")).expect("scratch dir");
        std::fs::write(dir.join("assets/scenes/yard.ron"), "(version: 1)").expect("scene");
        let manifest = dir.join(MANIFEST_FILE);
        std::fs::write(
            &manifest,
            r#"(version: 1, name: "Duel", game: (package: "duel", server: "duel-server"))"#,
        )
        .expect("manifest");
        let out = dir.join("dist");
        let game = dist::plan(&manifest, &out).expect("plans");
        let server = plan(&game, &out).expect("it has a server");
        (dir, game, server)
    }

    #[test]
    fn the_server_s_folder_holds_its_binary_the_assets_and_the_manifest() {
        let (dir, game, server) = scratch_game();
        let built = dir.join("built-server");
        std::fs::write(&built, "a server").expect("stub binary");

        package(&game, &server, &built).expect("packages");

        assert_eq!(
            std::fs::read_to_string(&server.executable).expect("copied"),
            "a server"
        );
        assert_eq!(
            std::fs::read_to_string(server.folder.join(SHIPPED_ASSETS).join("scenes/yard.ron"))
                .expect("the assets are copied"),
            "(version: 1)"
        );
        let shipped_manifest = fanalor_player::Manifest::load(&server.folder.join(MANIFEST_FILE))
            .expect("the shipped manifest reads");
        assert_eq!(shipped_manifest, shipped(&game.manifest));
        assert_eq!(shipped_manifest.assets, PathBuf::from(SHIPPED_ASSETS));

        // Packaged again over itself, as a second `dist` does.
        std::fs::write(&built, "a newer server").expect("stub binary");
        package(&game, &server, &built).expect("packages over its last build");
        assert_eq!(
            std::fs::read_to_string(&server.executable).expect("copied"),
            "a newer server"
        );
    }

    #[test]
    fn a_missing_server_binary_is_an_error() {
        let (dir, game, server) = scratch_game();
        let error = package(&game, &server, &dir.join("nowhere")).expect_err("refused");
        assert!(error.contains("nowhere"), "{error}");
    }

    #[test]
    fn a_build_with_no_server_ships_none() {
        let native =
            dist::plan(&workspace().join("platformer.build.ron"), Path::new("out")).expect("plans");
        assert_eq!(plan(&native, Path::new("out")), None);
        let player = dist::plan(&workspace().join("build.ron"), Path::new("out")).expect("plans");
        assert_eq!(plan(&player, Path::new("out")), None);
    }
}
