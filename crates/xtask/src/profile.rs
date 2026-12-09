//! The Cargo profile every shipped build is made with, and where cargo
//! leaves what it builds.
//!
//! `dist` (the root `Cargo.toml`) is release with fat LTO and one codegen
//! unit: a smaller, faster binary for a relink measured in minutes, so the
//! builds that ship pay it and everyday `--release` builds do not
//! (docs/decisions/d154-shipped-builds-use-a-dist-profile-and-release.md).
//! The game's binary, its server and its wasm are all built through here,
//! so the name is spelled once.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The profile's name, as the root manifest's `[profile.dist]` spells it.
pub const PROFILE: &str = "dist";

/// `cargo build --profile dist`, run in `workspace`; the caller adds what
/// to build.
pub fn cargo_build(workspace: &Path) -> Command {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command
        .current_dir(workspace)
        .args(["build", "--profile", PROFILE]);
    command
}

/// The folder a `dist` build run in `workspace` leaves its artifacts in,
/// for `triple` when it is a cross build (`--target`).
pub fn artifact_dir(workspace: &Path, triple: Option<&str>) -> PathBuf {
    artifact_dir_in(
        workspace,
        std::env::var_os("CARGO_TARGET_DIR").as_deref(),
        triple,
    )
}

/// [`artifact_dir`] with `CARGO_TARGET_DIR` given: `<target>/[<triple>/]dist`.
/// A relative target dir is cargo's, resolved from the folder cargo runs
/// in — `workspace`.
fn artifact_dir_in(workspace: &Path, target_dir: Option<&OsStr>, triple: Option<&str>) -> PathBuf {
    let mut dir = match target_dir {
        Some(dir) => workspace.join(dir),
        None => workspace.join("target"),
    };
    if let Some(triple) = triple {
        dir.push(triple);
    }
    dir.join(PROFILE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_native_build_lands_under_the_profile_s_own_folder() {
        assert_eq!(
            artifact_dir_in(Path::new("ws"), None, None),
            Path::new("ws").join("target").join("dist")
        );
    }

    #[test]
    fn a_cross_build_lands_under_its_triple() {
        assert_eq!(
            artifact_dir_in(Path::new("ws"), None, Some("wasm32-unknown-unknown")),
            Path::new("ws/target/wasm32-unknown-unknown/dist")
        );
    }

    #[test]
    fn the_target_dir_is_cargo_s_absolute_or_relative_to_the_workspace() {
        let absolute = std::env::temp_dir().join("fanalor-target");
        assert_eq!(
            artifact_dir_in(Path::new("ws"), Some(absolute.as_os_str()), None),
            absolute.join("dist")
        );
        assert_eq!(
            artifact_dir_in(Path::new("ws"), Some(OsStr::new("out")), None),
            Path::new("ws/out/dist")
        );
    }

    #[test]
    fn the_profile_is_the_one_the_workspace_defines() {
        let manifest =
            std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml"))
                .expect("the workspace manifest");
        assert!(
            manifest.contains(&format!("[profile.{PROFILE}]")),
            "the root Cargo.toml defines [profile.{PROFILE}]"
        );
    }
}
