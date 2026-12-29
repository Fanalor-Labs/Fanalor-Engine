//! The Cargo profile every shipped build is made with, and where cargo
//! leaves what it builds.
//!
//! `dist` (the root `Cargo.toml`) is release with fat LTO and one codegen
//! unit: a smaller, faster binary for a relink measured in minutes, so the
//! builds that ship pay it and everyday `--release` builds do not
//! (docs/decisions/d154-shipped-builds-use-a-dist-profile-and-release.md).
//! The game's binary, its server and its wasm are all built through here,
//! so the name is spelled once.
//!
//! `FANALOR_DIST_PROFILE=release` builds them with plain `release`
//! instead: CI's web tests set it, as each of their games would otherwise
//! pay a fat-LTO link on every pull request; the Pages job, which ships,
//! keeps `dist`. Only those two values are accepted.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The profile's name, as the root manifest's `[profile.dist]` spells it.
pub const PROFILE: &str = "dist";

/// The variable that swaps [`PROFILE`] for `release` (the module's doc).
pub const OVERRIDE_VAR: &str = "FANALOR_DIST_PROFILE";

/// The profile this run builds with: [`PROFILE`], or `release` where
/// [`OVERRIDE_VAR`] asks for it. Any other value is an error, not a guess.
pub fn chosen() -> Result<&'static str, String> {
    match std::env::var(OVERRIDE_VAR) {
        Ok(value) => chosen_from(Some(&value)),
        Err(std::env::VarError::NotPresent) => chosen_from(None),
        Err(std::env::VarError::NotUnicode(_)) => Err(format!("{OVERRIDE_VAR} is not valid UTF-8")),
    }
}

/// [`chosen`] with the variable's value given.
fn chosen_from(value: Option<&str>) -> Result<&'static str, String> {
    match value {
        None | Some("") => Ok(PROFILE),
        Some(value) if value == PROFILE => Ok(PROFILE),
        Some("release") => Ok("release"),
        Some(other) => Err(format!(
            "{OVERRIDE_VAR}={other}: expected `{PROFILE}` or `release`"
        )),
    }
}

/// `cargo build --profile <profile>`, run in `workspace`; the caller adds
/// what to build.
pub fn cargo_build(workspace: &Path, profile: &str) -> Command {
    cargo(workspace, "build", profile)
}

/// `cargo <task> --profile <profile>`, run in `workspace`; the caller adds
/// what to build.
pub fn cargo(workspace: &Path, task: &str, profile: &str) -> Command {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command
        .current_dir(workspace)
        .args([task, "--profile", profile]);
    command
}

/// The folder a `profile` build run in `workspace` leaves its artifacts
/// in, for `triple` when it is a cross build (`--target`).
pub fn artifact_dir(workspace: &Path, profile: &str, triple: Option<&str>) -> PathBuf {
    artifact_dir_in(
        workspace,
        std::env::var_os("CARGO_TARGET_DIR").as_deref(),
        profile,
        triple,
    )
}

/// [`artifact_dir`] with `CARGO_TARGET_DIR` given:
/// `<target>/[<triple>/]<profile>`. A relative target dir is cargo's,
/// resolved from the folder cargo runs in — `workspace`.
fn artifact_dir_in(
    workspace: &Path,
    target_dir: Option<&OsStr>,
    profile: &str,
    triple: Option<&str>,
) -> PathBuf {
    let mut dir = match target_dir {
        Some(dir) => workspace.join(dir),
        None => workspace.join("target"),
    };
    if let Some(triple) = triple {
        dir.push(triple);
    }
    dir.join(profile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_native_build_lands_under_the_profile_s_own_folder() {
        assert_eq!(
            artifact_dir_in(Path::new("ws"), None, PROFILE, None),
            Path::new("ws").join("target").join("dist")
        );
    }

    #[test]
    fn a_cross_build_lands_under_its_triple() {
        assert_eq!(
            artifact_dir_in(
                Path::new("ws"),
                None,
                PROFILE,
                Some("wasm32-unknown-unknown")
            ),
            Path::new("ws/target/wasm32-unknown-unknown/dist")
        );
    }

    #[test]
    fn the_target_dir_is_cargo_s_absolute_or_relative_to_the_workspace() {
        let absolute = std::env::temp_dir().join("fanalor-target");
        assert_eq!(
            artifact_dir_in(Path::new("ws"), Some(absolute.as_os_str()), PROFILE, None),
            absolute.join("dist")
        );
        assert_eq!(
            artifact_dir_in(Path::new("ws"), Some(OsStr::new("out")), PROFILE, None),
            Path::new("ws/out/dist")
        );
    }

    #[test]
    fn the_override_picks_release_or_dist_and_refuses_anything_else() {
        assert_eq!(chosen_from(None), Ok(PROFILE));
        assert_eq!(chosen_from(Some("")), Ok(PROFILE));
        assert_eq!(chosen_from(Some(PROFILE)), Ok(PROFILE));
        assert_eq!(chosen_from(Some("release")), Ok("release"));
        let refused = chosen_from(Some("dev")).expect_err("dev is not offered");
        assert!(refused.contains(OVERRIDE_VAR), "{refused}");
    }

    #[test]
    fn a_release_build_lands_under_release() {
        assert_eq!(
            artifact_dir_in(
                Path::new("ws"),
                None,
                "release",
                Some("wasm32-unknown-unknown")
            ),
            Path::new("ws/target/wasm32-unknown-unknown/release")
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
