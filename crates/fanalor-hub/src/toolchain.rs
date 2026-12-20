//! Whether this machine can build a project: `cargo`, and `rustup` beside
//! it, found before any build is started.
//!
//! The Hub builds every project with the user's own Rust, as Fyrox's
//! project manager does; installing it is the user's (rustup's installer
//! asks questions only they can answer: a path, the Visual Studio build
//! tools). So a missing `cargo` is a screen saying what to install, and no
//! build.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use fanalor_core::saves::dir::Platform;

/// The programs a build runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toolchain {
    /// `cargo`, which every build, update and task runs through.
    pub cargo: PathBuf,
    /// `rustup`, which honours a project's `rust-toolchain.toml`; `None`
    /// for a Rust installed another way, which builds with what it has.
    pub rustup: Option<PathBuf>,
}

/// No `cargo` was found: what to install, for this platform.
///
/// Non-exhaustive: a 0.6.x patch may say more, so it is made with
/// [`Missing::new`] outside this crate, never spelled out (stage 173b):
///
/// ```compile_fail
/// use fanalor_core::saves::dir::Platform;
/// use fanalor_hub::toolchain::Missing;
///
/// let missing = Missing {
///     searched: Vec::new(),
///     instructions: "install Rust",
///     platform: Platform::Unix,
/// };
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Missing {
    /// Where it was looked for, for the screen.
    pub searched: Vec<PathBuf>,
    /// rustup's instructions for the platform.
    pub instructions: &'static str,
    /// The platform looked on, which says where rustup puts `cargo`.
    pub platform: Platform,
}

impl Missing {
    /// `cargo` not found on `platform` in `searched`.
    pub fn new(platform: Platform, searched: Vec<PathBuf>) -> Self {
        Self {
            searched,
            instructions: instructions(platform),
            platform,
        }
    }
}

impl std::fmt::Display for Missing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let home = match self.platform {
            Platform::Windows => r"%USERPROFILE%\.cargo\bin",
            _ => "~/.cargo/bin",
        };
        write!(
            f,
            "Rust is not installed: no `cargo` on PATH or in {home}.\n{}",
            self.instructions
        )
    }
}

impl Toolchain {
    /// The toolchain on this machine: [`find_in`] over this process's
    /// environment.
    pub fn find() -> Result<Self, Missing> {
        find_in(
            Platform::current(),
            std::env::var_os("PATH").as_deref(),
            |key| std::env::var_os(key),
        )
    }
}

/// Looks for `cargo` and `rustup` in each folder of `path`, then in
/// `$CARGO_HOME/bin` and `~/.cargo/bin` — where rustup installs them, and
/// where a Hub started before the installer changed `PATH` still finds
/// them.
pub fn find_in(
    platform: Platform,
    path: Option<&OsStr>,
    env: impl Fn(&str) -> Option<OsString>,
) -> Result<Toolchain, Missing> {
    let mut folders: Vec<PathBuf> = path.map_or_else(Vec::new, |path| {
        std::env::split_paths(path)
            .filter(|dir| !dir.as_os_str().is_empty())
            .collect()
    });
    if let Some(home) = env("CARGO_HOME").map(PathBuf::from) {
        folders.push(home.join("bin"));
    }
    let home = match platform {
        Platform::Windows => env("USERPROFILE"),
        _ => env("HOME"),
    };
    if let Some(home) = home.map(PathBuf::from) {
        folders.push(home.join(".cargo").join("bin"));
    }
    let find = |name: &str| {
        let file = executable(platform, name);
        folders
            .iter()
            .map(|dir| dir.join(&file))
            .find(|candidate| candidate.is_file())
    };
    match find("cargo") {
        Some(cargo) => Ok(Toolchain {
            cargo,
            rustup: find("rustup"),
        }),
        None => Err(Missing::new(platform, folders)),
    }
}

/// `name` as an executable's file name on `platform`.
fn executable(platform: Platform, name: &str) -> String {
    match platform {
        Platform::Windows => format!("{name}.exe"),
        _ => name.to_owned(),
    }
}

/// How to install Rust on `platform`, as rustup.rs says it.
pub fn instructions(platform: Platform) -> &'static str {
    match platform {
        Platform::Windows => {
            "Install Rust with rustup: download rustup-init.exe from https://rustup.rs and run it; it offers to install the Visual Studio C++ build tools Rust needs. Then restart Fanalor Hub."
        }
        Platform::MacOs => {
            "Install Rust with rustup: run `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh` in a terminal (and `xcode-select --install` if it asks for a linker). Then restart Fanalor Hub."
        }
        Platform::Unix | Platform::Web => {
            "Install Rust with rustup: run `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh` in a terminal. The engine also needs a C linker and the ALSA and udev headers (Debian and Ubuntu: `sudo apt install build-essential pkg-config libasound2-dev libudev-dev`). Then restart Fanalor Hub."
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use std::path::Path;

    use fanalor_testkit::Scratch;

    use super::*;

    fn env(pairs: &[(&str, &Path)]) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, OsString> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.as_os_str().to_owned()))
            .collect();
        move |key| map.get(key).cloned()
    }

    #[test]
    fn no_cargo_on_path_or_in_home_is_missing_with_rustups_instructions() {
        let dir = Scratch::new("hub-toolchain-none");
        let path = std::env::join_paths([dir.join("bin")]).expect("a PATH");
        let missing = find_in(Platform::Unix, Some(&path), env(&[("HOME", &dir)]))
            .expect_err("no cargo anywhere");
        assert_eq!(missing.searched.len(), 2, "{:?}", missing.searched);
        assert!(missing.instructions.contains("sh.rustup.rs"));
        let windows = find_in(Platform::Windows, None, env(&[])).expect_err("none");
        assert_eq!(windows.searched.len(), 0);
        assert!(windows.instructions.contains("rustup-init.exe"));
        assert!(windows.to_string().contains(r"%USERPROFILE%\.cargo\bin"));
        assert!(missing.to_string().contains("~/.cargo/bin"));
    }

    #[test]
    fn cargo_is_found_on_path_first_then_in_1_home_folder() {
        let dir = Scratch::new("hub-toolchain-found");
        let on_path = dir.join("tools");
        let home_bin = dir.join(".cargo").join("bin");
        for folder in [&on_path, &home_bin] {
            std::fs::create_dir_all(folder).expect("folder");
            std::fs::write(folder.join("cargo"), "").expect("a cargo");
        }
        std::fs::write(home_bin.join("rustup"), "").expect("a rustup");
        let path = std::env::join_paths([&on_path]).expect("a PATH");
        let found = find_in(Platform::Unix, Some(&path), env(&[("HOME", &dir)])).expect("found");
        assert_eq!(found.cargo, on_path.join("cargo"));
        assert_eq!(found.rustup, Some(home_bin.join("rustup")));

        let empty = std::env::join_paths([dir.join("nothing")]).expect("a PATH");
        let found = find_in(Platform::Unix, Some(&empty), env(&[("HOME", &dir)])).expect("found");
        assert_eq!(found.cargo, home_bin.join("cargo"));
    }
}
