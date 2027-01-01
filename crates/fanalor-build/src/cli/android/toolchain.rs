//! Finding the Android SDK, its tools and the NDK's clang.
//!
//! Read from the variables every Android tool reads, the newest of each
//! part, and checked rather than installed: what is missing is named with
//! the `sdkmanager` line that brings it, as `web.rs` does `wasm-bindgen`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::machine::Machine;
use super::{library, MIN_SDK, TARGET_SDK};

/// The parts named when none is installed: the ones this was built with.
const PLATFORM: &str = "platforms;android-35";
const BUILD_TOOLS: &str = "build-tools;35.0.0";
const NDK: &str = "ndk;27.2.12479018";

/// The first build-tools whose `zipalign` knows 16 KB pages (`-P 16`).
const MIN_BUILD_TOOLS: u32 = 35;

/// The machine the build runs on, as the SDK and the NDK name it.
#[derive(Debug, Clone, Copy)]
struct Host {
    /// Windows, where programs are `.exe` and scripts `.bat` or `.cmd`.
    windows: bool,
    /// The NDK's folder of programs for it.
    tag: &'static str,
}

impl Host {
    fn current() -> Self {
        if cfg!(windows) {
            Self {
                windows: true,
                tag: "windows-x86_64",
            }
        } else if cfg!(target_os = "macos") {
            // Universal binaries, on either processor.
            Self {
                windows: false,
                tag: "darwin-x86_64",
            }
        } else {
            Self {
                windows: false,
                tag: "linux-x86_64",
            }
        }
    }

    /// The file name of `name`, whose Windows suffix is `suffix`.
    fn file(self, name: &str, suffix: &str) -> String {
        if self.windows {
            format!("{name}{suffix}")
        } else {
            name.to_owned()
        }
    }
}

/// Every program a build runs.
#[derive(Debug, Default, PartialEq)]
pub struct Toolchain {
    /// The platform's `android.jar`, which `aapt2` links against.
    pub android_jar: PathBuf,
    /// Compiles and links the manifest and the icon.
    pub aapt2: PathBuf,
    /// Adds files to an APK, which `aapt2` cannot do.
    pub aapt: PathBuf,
    /// Puts the library on a page.
    pub zipalign: PathBuf,
    /// Signs the APK.
    pub apksigner: PathBuf,
    /// Makes the debug key.
    pub keytool: PathBuf,
    /// The NDK's C compiler for the oldest Android built for, and linker.
    pub clang: PathBuf,
    /// Its C++ compiler.
    pub clang_cpp: PathBuf,
    /// Its archiver.
    pub ar: PathBuf,
    /// Reads what a library needs and exports.
    pub readelf: PathBuf,
    /// The NDK's C++ runtime, shipped when something links it.
    pub cpp_shared: PathBuf,
}

impl Toolchain {
    /// The toolchain this process's environment names, Java included, with
    /// the compilers for `machine`.
    pub fn find(machine: Machine) -> Result<Self, String> {
        let tools = Self::find_in(Host::current(), machine, |key| {
            // From the root of the disk: some tools run in another folder.
            let folder = std::env::var_os(key).filter(|value| !value.is_empty())?;
            let whole = std::path::absolute(&folder);
            Some(whole.map_or(folder, PathBuf::into_os_string))
        })?;
        // `apksigner` is a script around `java`, whichever key signs.
        let java = tools
            .keytool
            .with_file_name(Host::current().file("java", ".exe"));
        Command::new(java).arg("-version").output().map_err(|_| {
            "Java is not installed, and Android's tools need it: install a JDK, 17 or newer \
                 (`sudo dnf install java-latest-openjdk-devel`, \
                 `winget install EclipseAdoptium.Temurin.21.JDK`), or set JAVA_HOME to one"
        })?;
        Ok(tools)
    }

    /// [`find`](Self::find)'s SDK and NDK, on `host` with `env`'s variables.
    fn find_in(
        host: Host,
        machine: Machine,
        env: impl Fn(&str) -> Option<OsString>,
    ) -> Result<Self, String> {
        let folder = |key: &str| {
            env(key)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        let sdk = folder("ANDROID_HOME")
            .or_else(|| folder("ANDROID_SDK_ROOT"))
            .ok_or(format!(
                "no Android SDK: set ANDROID_HOME to its folder (docs/ANDROID.md). \
                 What a build needs in it: {}",
                install(&[PLATFORM, BUILD_TOOLS, NDK])
            ))?;

        let mut missing = Vec::new();
        let platform = newest(&sdk.join("platforms"), |name, path| {
            numbers(name.strip_prefix("android-")?)
                .filter(|version| version[0] >= TARGET_SDK)
                .filter(|_| path.join("android.jar").is_file())
        });
        if platform.is_none() {
            missing.push(PLATFORM);
        }
        let programs = [
            host.file("aapt2", ".exe"),
            host.file("aapt", ".exe"),
            host.file("zipalign", ".exe"),
            host.file("apksigner", ".bat"),
        ];
        let build_tools = newest(&sdk.join("build-tools"), |name, path| {
            numbers(name)
                .filter(|version| version[0] >= MIN_BUILD_TOOLS)
                .filter(|_| programs.iter().all(|file| path.join(file).is_file()))
        });
        if build_tools.is_none() {
            missing.push(BUILD_TOOLS);
        }

        let prebuilt = Path::new("toolchains/llvm/prebuilt").join(host.tag);
        let compiler = format!("{}{MIN_SDK}-clang", machine.target());
        let clang = prebuilt.join("bin").join(host.file(&compiler, ".cmd"));
        let ndk = match folder("ANDROID_NDK_HOME") {
            Some(ndk) if ndk.join(&clang).is_file() => Some(ndk),
            Some(ndk) => {
                return Err(format!(
                    "ANDROID_NDK_HOME is {}, which has no {}; unset it, or install one with {}",
                    ndk.display(),
                    clang.display(),
                    install(&[NDK])
                ))
            }
            None => newest(&sdk.join("ndk"), |name, path| {
                numbers(name).filter(|_| path.join(&clang).is_file())
            })
            .map(|(_, path)| path),
        };
        if ndk.is_none() {
            missing.push(NDK);
        }

        let (Some((_, platform)), Some((_, build_tools)), Some(ndk)) = (platform, build_tools, ndk)
        else {
            return Err(format!(
                "the Android SDK at {} lacks what a build needs; install it with {}",
                sdk.display(),
                install(&missing)
            ));
        };
        let [aapt2, aapt, zipalign, apksigner] = programs.map(|file| build_tools.join(file));
        let bin = ndk.join(&prebuilt).join("bin");
        let keytool = host.file("keytool", ".exe");
        Ok(Self {
            android_jar: platform.join("android.jar"),
            aapt2,
            aapt,
            zipalign,
            apksigner,
            keytool: match folder("JAVA_HOME") {
                Some(java) => java.join("bin").join(keytool),
                None => PathBuf::from(keytool),
            },
            clang: ndk.join(&clang),
            clang_cpp: bin.join(host.file(&format!("{compiler}++"), ".cmd")),
            ar: bin.join(host.file("llvm-ar", ".exe")),
            readelf: bin.join(host.file("llvm-readelf", ".exe")),
            cpp_shared: ndk
                .join(&prebuilt)
                .join("sysroot/usr/lib")
                .join(machine.target())
                .join(library::CPP_SHARED),
        })
    }
}

/// The command that installs `parts`.
fn install(parts: &[&str]) -> String {
    let quoted: Vec<_> = parts.iter().map(|part| format!("\"{part}\"")).collect();
    format!("`sdkmanager {}`", quoted.join(" "))
}

/// The entry of `folder` with the highest version, as `version` reads it
/// from an entry's name and path; `None` from it passes the entry over.
fn newest(
    folder: &Path,
    version: impl Fn(&str, &Path) -> Option<Vec<u32>>,
) -> Option<(Vec<u32>, PathBuf)> {
    std::fs::read_dir(folder)
        .ok()?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let path = entry.path();
            Some((version(entry.file_name().to_str()?, &path)?, path))
        })
        .max()
}

/// `35.0.0` as its numbers; `None` for a preview (`36.0.0-rc1`) or a name
/// that is no version.
fn numbers(version: &str) -> Option<Vec<u32>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

/// Refuses a Rust toolchain without the Android target, before the build
/// that would fail on the first crate.
pub fn check_rust_target(machine: Machine, workspace: &Path) -> Result<(), String> {
    let target = machine.target();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = Command::new(rustc)
        .current_dir(workspace)
        .args(["--print", "target-libdir", "--target", target])
        .output()
        .map_err(|e| format!("could not run rustc: {e}"))?;
    let folder = String::from_utf8_lossy(&output.stdout);
    if output.status.success() && Path::new(folder.trim()).is_dir() {
        Ok(())
    } else {
        Err(format!(
            "Rust's Android target is not installed; install it with `rustup target add {target}`"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINUX: Host = Host {
        windows: false,
        tag: "linux-x86_64",
    };
    const WINDOWS: Host = Host {
        windows: true,
        tag: "windows-x86_64",
    };

    fn put(root: &Path, files: &[&str]) {
        for file in files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("folders");
            std::fs::write(path, "").expect("file");
        }
    }

    fn sdk() -> fanalor_testkit::Scratch {
        fanalor_testkit::Scratch::new("fanalor-android-sdk")
    }

    fn at(sdk: &Path) -> impl Fn(&str) -> Option<OsString> + '_ {
        move |key| (key == "ANDROID_HOME").then(|| sdk.into())
    }

    #[test]
    fn the_newest_whole_part_of_each_is_taken() {
        let sdk = sdk();
        put(
            &sdk,
            &[
                "platforms/android-9/android.jar",
                "platforms/android-35/android.jar",
                "platforms/android-Baklava/android.jar",
                "platforms/android-36/not-downloaded-yet",
                "build-tools/35.0.0/aapt2",
                "build-tools/35.0.0/aapt",
                "build-tools/35.0.0/zipalign",
                "build-tools/35.0.0/apksigner",
                "build-tools/36.0.0-rc1/aapt2",
                "ndk/9.0.1/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang",
                "ndk/27.2.1/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang",
            ],
        );
        let tools = Toolchain::find_in(LINUX, Machine::Phone, at(&sdk)).expect("finds");
        assert!(tools.android_jar.ends_with("android-35/android.jar"));
        assert_eq!(tools.aapt2, sdk.join("build-tools/35.0.0/aapt2"));
        assert!(tools.clang.starts_with(sdk.join("ndk/27.2.1")));
        assert!(tools
            .clang_cpp
            .ends_with("bin/aarch64-linux-android28-clang++"));
        assert_eq!(tools.keytool, Path::new("keytool"));
    }

    #[test]
    fn windows_names_its_programs_and_scripts() {
        let sdk = sdk();
        let ndk = sdk.join("elsewhere");
        put(
            &sdk,
            &[
                "platforms/android-36.1/android.jar",
                "build-tools/36.0.0/aapt2.exe",
                "build-tools/36.0.0/aapt.exe",
                "build-tools/36.0.0/zipalign.exe",
                "build-tools/36.0.0/apksigner.bat",
                "elsewhere/toolchains/llvm/prebuilt/windows-x86_64/bin/aarch64-linux-android28-clang.cmd",
            ],
        );
        let tools = Toolchain::find_in(WINDOWS, Machine::Phone, |key| match key {
            "ANDROID_SDK_ROOT" => Some(sdk.as_os_str().to_owned()),
            "ANDROID_NDK_HOME" => Some(ndk.clone().into()),
            "JAVA_HOME" => Some("jdk".into()),
            _ => None,
        })
        .expect("finds");
        assert!(tools.android_jar.ends_with("android-36.1/android.jar"));
        assert!(tools.apksigner.ends_with("apksigner.bat"));
        assert!(tools.ar.ends_with("llvm-ar.exe"));
        assert!(tools
            .clang_cpp
            .ends_with("aarch64-linux-android28-clang++.cmd"));
        assert_eq!(tools.keytool, Path::new("jdk/bin/keytool.exe"));
    }

    #[test]
    fn the_emulator_s_build_has_the_compilers_and_the_runtime_of_its_processor() {
        let sdk = sdk();
        let bin = "ndk/27.2.1/toolchains/llvm/prebuilt/linux-x86_64/bin";
        let clang = format!("{bin}/x86_64-linux-android28-clang");
        put(
            &sdk,
            &[
                "platforms/android-35/android.jar",
                "build-tools/35.0.0/aapt2",
                "build-tools/35.0.0/aapt",
                "build-tools/35.0.0/zipalign",
                "build-tools/35.0.0/apksigner",
                &clang,
            ],
        );
        let tools = Toolchain::find_in(LINUX, Machine::Emulator, at(&sdk)).expect("finds");
        assert_eq!(tools.clang, sdk.join(&clang));
        assert_eq!(tools.clang_cpp, sdk.join(format!("{clang}++")));
        assert!(tools
            .cpp_shared
            .ends_with("sysroot/usr/lib/x86_64-linux-android/libc++_shared.so"));
        assert!(
            Toolchain::find_in(LINUX, Machine::Phone, at(&sdk)).is_err(),
            "the phone's are not there"
        );
    }

    #[test]
    fn what_is_missing_is_named_with_its_install_command() {
        let none = Toolchain::find_in(LINUX, Machine::Phone, |_| None).expect_err("no SDK");
        assert!(none.contains("ANDROID_HOME"), "{none}");

        let sdk = sdk();
        put(
            &sdk,
            &[
                "platforms/android-35/android.jar",
                // Too old for 16 KB pages.
                "build-tools/34.0.0/aapt2",
                "build-tools/34.0.0/aapt",
                "build-tools/34.0.0/zipalign",
                "build-tools/34.0.0/apksigner",
            ],
        );
        let error = Toolchain::find_in(LINUX, Machine::Phone, at(&sdk)).expect_err("lacks two");
        assert!(
            error.ends_with("`sdkmanager \"build-tools;35.0.0\" \"ndk;27.2.12479018\"`"),
            "{error}"
        );
    }

    #[test]
    fn a_wrong_ndk_home_is_an_error_not_a_guess() {
        let sdk = sdk();
        let error = Toolchain::find_in(LINUX, Machine::Phone, |key| match key {
            "ANDROID_HOME" => Some(sdk.as_os_str().to_owned()),
            "ANDROID_NDK_HOME" => Some("no/ndk/here".into()),
            _ => None,
        })
        .expect_err("refused");
        assert!(error.contains("ANDROID_NDK_HOME"), "{error}");
    }
}
