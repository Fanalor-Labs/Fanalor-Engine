//! The game's library, built for the phone and checked for its entry point.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;

use super::tool;
use super::toolchain::Toolchain;
use crate::cli::profile;

/// The Rust target, and the NDK's name for it: 64-bit ARM, which every
/// phone Google Play still serves new games to has.
pub const TARGET: &str = "aarch64-linux-android";

/// Android's name for it: the library's folder in an APK.
const ABI: &str = "arm64-v8a";

/// The NDK's C++ runtime, which is not on the phone.
pub const CPP_SHARED: &str = "libc++_shared.so";

/// Pages of 16 KB, which phones with Android 15 may have and Google Play
/// asks for: a library aligned to 4 KB does not load on them.
const PAGE_SIZE: &str = "link-arg=-Wl,-z,max-page-size=16384";

/// The function `NativeActivity` calls, which winit's Android backend
/// defines, and the one that calls, which the game does.
const ACTIVITY_ENTRY: &str = "ANativeActivity_onCreate";
const GAME_ENTRY: &str = "android_main";

/// A library cargo built.
#[derive(Debug, PartialEq)]
pub struct Library {
    /// Its name as `NativeActivity` asks for it, without `lib` and `.so`.
    pub name: String,
    /// The `.so`.
    path: PathBuf,
}

/// What `cargo build --message-format json` says of each thing it built.
#[derive(Deserialize)]
struct Message {
    reason: String,
    #[serde(default)]
    filenames: Vec<PathBuf>,
}

/// What cargo is given after `rustc --profile <profile>`.
///
/// `cargo rustc` for its `--crate-type`: the library alone as a `cdylib`,
/// which the `dist` profile's LTO needs — a crate that is an `rlib` too is
/// built without it.
fn cargo_args(package: &str) -> [&str; 12] {
    [
        "--target",
        TARGET,
        "--package",
        package,
        "--lib",
        "--crate-type",
        "cdylib",
        "--message-format",
        "json-render-diagnostics",
        "--",
        "-C",
        PAGE_SIZE,
    ]
}

/// The variables that hand cargo, and the `cc` crate in build scripts, the
/// NDK's compilers.
fn environment(tools: &Toolchain) -> [(&'static str, &Path); 4] {
    [
        (
            "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER",
            tools.clang.as_path(),
        ),
        ("CC_aarch64_linux_android", &tools.clang),
        ("CXX_aarch64_linux_android", &tools.clang_cpp),
        ("AR_aarch64_linux_android", &tools.ar),
    ]
}

/// Builds `package`'s library with `chosen`, its own workspace `workspace`.
pub fn build(
    tools: &Toolchain,
    workspace: &Path,
    chosen: &str,
    package: &str,
) -> Result<Library, String> {
    let output = profile::cargo(workspace, "rustc", chosen)
        .args(cargo_args(package))
        .envs(environment(tools))
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("could not run cargo: {e}"))?;
    if !output.status.success() {
        return Err(format!("the Android build failed ({})", output.status));
    }
    let library = built(&String::from_utf8_lossy(&output.stdout))
        .ok_or(format!("cargo built no library for `{package}`"))?;
    let mut readelf = Command::new(&tools.readelf);
    readelf.args(["--dyn-syms", "--wide"]).arg(&library.path);
    check_entry(&tool::run(&mut readelf, "llvm-readelf")?, package)?;
    Ok(library)
}

/// The library among cargo's messages: the last `.so`, as a package is
/// built after everything it depends on.
fn built(messages: &str) -> Option<Library> {
    messages
        .lines()
        .filter_map(|line| serde_json::from_str::<Message>(line).ok())
        .filter(|message| message.reason == "compiler-artifact")
        .flat_map(|message| message.filenames)
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?;
            let name = name.strip_prefix("lib")?.strip_suffix(".so")?.to_owned();
            Some(Library { name, path })
        })
        .next_back()
}

/// Refuses a library Android could install but not start, by the symbols
/// `llvm-readelf --dyn-syms` lists.
fn check_entry(symbols: &str, package: &str) -> Result<(), String> {
    // `Num: Value Size Type Bind Vis Ndx Name`; `UND` is one it lacks.
    let defined = |symbol: &str| {
        symbols.lines().find_map(|line| {
            let mut columns = line.split_whitespace().skip(6);
            let section = columns.next()?;
            let name = columns.next()?.split('@').next()?;
            (name == symbol).then_some(section != "UND")
        })
    };
    // The game's entry may be defined and not exported, but never missing.
    if defined(ACTIVITY_ENTRY) == Some(true) && defined(GAME_ENTRY) != Some(false) {
        return Ok(());
    }
    Err(format!(
        "`{package}`'s library has no Android entry point: add \
         `fanalor_core::android_main!(start);` to its lib.rs, `start` being \
         `fn() -> Result<(), String>` (docs/ANDROID.md)"
    ))
}

/// Whether a library needs the NDK's C++ runtime, by the dynamic section
/// `llvm-readelf -d` lists.
fn needs_cpp_shared(dynamic: &str) -> bool {
    dynamic
        .lines()
        .any(|line| line.contains("NEEDED") && line.contains(CPP_SHARED))
}

impl Library {
    /// An empty folder beside the library to put the APK of `name`
    /// together in.
    pub fn stage(&self, name: &str) -> Result<PathBuf, String> {
        let stage = self.path.with_file_name("apk").join(name);
        let emptied = match std::fs::remove_dir_all(&stage) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => std::fs::create_dir_all(&stage),
        };
        emptied.map_err(|e| format!("could not empty {}: {e}", stage.display()))?;
        Ok(stage)
    }

    /// The libraries the APK ships, each with its entry there: this one,
    /// and the C++ runtime if it links it.
    pub fn entries(&self, tools: &Toolchain) -> Result<Vec<(PathBuf, String)>, String> {
        let mut entries = vec![(self.path.clone(), entry(&format!("lib{}.so", self.name)))];
        let mut readelf = Command::new(&tools.readelf);
        readelf.arg("-d").arg(&self.path);
        if needs_cpp_shared(&tool::run(&mut readelf, "llvm-readelf")?) {
            entries.push((tools.cpp_shared.clone(), entry(CPP_SHARED)));
        }
        Ok(entries)
    }
}

/// Where a library's `file` is in an APK.
fn entry(file: &str) -> String {
    format!("lib/{ABI}/{file}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_builds_the_library_alone_on_16_kb_pages() {
        assert_eq!(
            cargo_args("my-game").join(" "),
            "--target aarch64-linux-android --package my-game --lib --crate-type cdylib \
             --message-format json-render-diagnostics -- -C link-arg=-Wl,-z,max-page-size=16384"
        );
    }

    #[test]
    fn the_library_is_the_last_one_cargo_names() {
        let messages = r#"{"reason":"compiler-artifact","filenames":["/t/libdep.so"]}
{"reason":"build-script-executed","package_id":"x"}
{"reason":"compiler-artifact","filenames":["/t/libmy_game.so"]}
{"reason":"build-finished","success":true}"#;
        assert_eq!(
            built(messages),
            Some(Library {
                name: "my_game".to_owned(),
                path: PathBuf::from("/t/libmy_game.so"),
            })
        );
        assert_eq!(built(r#"{"reason":"build-finished","success":true}"#), None);
    }

    #[test]
    fn a_library_without_an_entry_point_is_refused() {
        const HEAD: &str = "   Num:    Value          Size Type    Bind   Vis       Ndx Name\n";
        const ACTIVITY: &str =
            "     9: 0000000000001234    40 FUNC    GLOBAL DEFAULT    13 ANativeActivity_onCreate\n";
        const NO_GAME: &str =
            "     2: 0000000000000000     0 NOTYPE  GLOBAL DEFAULT   UND android_main\n";
        const LIBC: &str =
            "     3: 0000000000000000     0 FUNC    GLOBAL DEFAULT   UND memcpy@LIBC (2)\n";
        let check = |symbols: &[&str]| check_entry(&symbols.concat(), "sky");
        assert_eq!(check(&[HEAD, LIBC, ACTIVITY]), Ok(()));
        assert!(check(&[HEAD, LIBC]).is_err());
        let error = check(&[HEAD, NO_GAME, ACTIVITY]).expect_err("no android_main");
        assert!(error.contains("android_main!(start)"), "{error}");
    }

    #[test]
    fn the_cpp_runtime_ships_only_when_linked() {
        let needed = "  0x0000000000000001 (NEEDED)  Shared library: [libc++_shared.so]\n";
        assert!(needs_cpp_shared(needed));
        assert!(!needs_cpp_shared(
            "  0x0000000000000001 (NEEDED)  Shared library: [libc.so]\n"
        ));
    }
}
