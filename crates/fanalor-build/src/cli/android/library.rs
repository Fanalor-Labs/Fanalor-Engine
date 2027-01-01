//! The game's library, built for the phone and checked for its entry point.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;

use super::machine::Machine;
use super::tool;
use super::toolchain::Toolchain;
use crate::cli::profile;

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
    /// What it was built for.
    machine: Machine,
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
fn cargo_args(machine: Machine, package: &str) -> [&str; 12] {
    [
        "--target",
        machine.target(),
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
fn environment(machine: Machine, tools: &Toolchain) -> [(String, &Path); 4] {
    let target = machine.target().replace('-', "_");
    [
        (
            format!("CARGO_TARGET_{}_LINKER", target.to_uppercase()),
            tools.clang.as_path(),
        ),
        (format!("CC_{target}"), &tools.clang),
        (format!("CXX_{target}"), &tools.clang_cpp),
        (format!("AR_{target}"), &tools.ar),
    ]
}

/// Builds `package`'s library for `machine` with `chosen`, its own
/// workspace `workspace`.
pub fn build(
    machine: Machine,
    tools: &Toolchain,
    workspace: &Path,
    chosen: &str,
    package: &str,
) -> Result<Library, String> {
    let output = profile::cargo(workspace, "rustc", chosen)
        .args(cargo_args(machine, package))
        .envs(environment(machine, tools))
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("could not run cargo: {e}"))?;
    if !output.status.success() {
        return Err(format!("the Android build failed ({})", output.status));
    }
    let library = built(machine, &String::from_utf8_lossy(&output.stdout))
        .ok_or(format!("cargo built no library for `{package}`"))?;
    let mut readelf = Command::new(&tools.readelf);
    readelf.args(["--dyn-syms", "--wide"]).arg(&library.path);
    check_entry(&tool::run(&mut readelf, "llvm-readelf")?, package)?;
    Ok(library)
}

/// The library among cargo's messages: the last `.so`, as a package is
/// built after everything it depends on.
fn built(machine: Machine, messages: &str) -> Option<Library> {
    messages
        .lines()
        .filter_map(|line| serde_json::from_str::<Message>(line).ok())
        .filter(|message| message.reason == "compiler-artifact")
        .flat_map(|message| message.filenames)
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?;
            let name = name.strip_prefix("lib")?.strip_suffix(".so")?.to_owned();
            Some(Library {
                name,
                path,
                machine,
            })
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
        let entry = |file: &str| format!("lib/{}/{file}", self.machine.abi());
        let mut entries = vec![(self.path.clone(), entry(&format!("lib{}.so", self.name)))];
        let mut readelf = Command::new(&tools.readelf);
        readelf.arg("-d").arg(&self.path);
        if needs_cpp_shared(&tool::run(&mut readelf, "llvm-readelf")?) {
            entries.push((tools.cpp_shared.clone(), entry(CPP_SHARED)));
        }
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_builds_the_library_alone_on_16_kb_pages() {
        assert_eq!(
            cargo_args(Machine::Phone, "my-game").join(" "),
            "--target aarch64-linux-android --package my-game --lib --crate-type cdylib \
             --message-format json-render-diagnostics -- -C link-arg=-Wl,-z,max-page-size=16384"
        );
        assert!(cargo_args(Machine::Emulator, "my-game").contains(&"x86_64-linux-android"));
    }

    #[test]
    fn cargo_and_cc_are_handed_the_compilers_of_the_target_built() {
        let keys = |machine| environment(machine, &Toolchain::default()).map(|(key, _)| key);
        assert_eq!(
            keys(Machine::Phone),
            [
                "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER",
                "CC_aarch64_linux_android",
                "CXX_aarch64_linux_android",
                "AR_aarch64_linux_android",
            ]
        );
        assert_eq!(
            keys(Machine::Emulator),
            [
                "CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER",
                "CC_x86_64_linux_android",
                "CXX_x86_64_linux_android",
                "AR_x86_64_linux_android",
            ]
        );
    }

    #[test]
    fn the_library_is_the_last_one_cargo_names() {
        let messages = r#"{"reason":"compiler-artifact","filenames":["/t/libdep.so"]}
{"reason":"build-script-executed","package_id":"x"}
{"reason":"compiler-artifact","filenames":["/t/libmy_game.so"]}
{"reason":"build-finished","success":true}"#;
        assert_eq!(
            built(Machine::Phone, messages),
            Some(Library {
                name: "my_game".to_owned(),
                path: PathBuf::from("/t/libmy_game.so"),
                machine: Machine::Phone,
            })
        );
        let nothing = r#"{"reason":"build-finished","success":true}"#;
        assert_eq!(built(Machine::Phone, nothing), None);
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
