//! `cargo xtask dist --android`: an APK `adb install` puts on a phone.
//!
//! The Android half of `dist`: the same manifest, the game's *library*
//! built for `aarch64-linux-android` — it carries the entry point
//! (`fanalor_core::android_main!`), which Android's own `NativeActivity`
//! loads — beside the pack a web build ships too (`pack.rs`). No Java, no
//! Kotlin, and so no Gradle: the SDK's own tools (`aapt2`, `aapt`,
//! `zipalign`, `apksigner`) make the file, as Godot's and Unity's
//! prebuilt templates spare a game an Android project of its own.
//!
//! ```text
//! dist/<name>-android/<name>.apk
//!   AndroidManifest.xml          generated (`manifest.rs`)
//!   lib/arm64-v8a/lib<game>.so   stored, aligned to 16 KB pages
//!   assets/game.pak              stored: the engine maps it
//! ```

mod apk;
mod library;
mod manifest;
mod settings;
mod signing;
mod tool;
mod toolchain;
mod version;

use std::path::{Path, PathBuf};

use crate::cli::dist::Plan;
use crate::cli::{pack, profile};
use manifest::App;
use settings::Settings;
use signing::Key;
use toolchain::Toolchain;

/// The oldest Android a build runs on: 9. The NDK's clang links against
/// this level too.
const MIN_SDK: u32 = 28;

/// The Android a game is made for: 15. Said here and not taken from the
/// platform installed, or one commit would behave in two ways from two
/// machines (from 16 on, Back no longer reaches a game as a key).
const TARGET_SDK: u32 = 35;

/// Where an Android build lands and what it is built from.
#[derive(Debug, PartialEq)]
pub struct AndroidPlan {
    /// `<out>/<name>-android/<name>.apk`.
    apk: PathBuf,
    /// The package whose library is the game.
    package: String,
    /// The application id: `android.ron`'s, or one made from the package.
    id: String,
    /// `android.ron`, or its defaults.
    settings: Settings,
    /// The icon `android.ron` names, found beside it.
    icon: Option<PathBuf>,
}

/// Lays the Android build of `plan`, read from `manifest_path`, out under
/// `out`.
pub fn plan(plan: &Plan, manifest_path: &Path, out: &Path) -> Result<AndroidPlan, String> {
    let game = plan.manifest.game.as_ref().ok_or(
        "an Android build needs a game with code: the manifest names no `game: (package: …)`, \
         and the player that runs a scene alone has no Android library",
    )?;
    if game.is_example() {
        return Err(format!(
            "an Android build is a package's library, and `{}` is an example; \
             move the game to a package of its own",
            game.target_name()
        ));
    }
    let path = settings::path_beside(manifest_path);
    let settings = Settings::load(&path)?;
    let id = settings.id_for(&game.package)?;
    let icon = settings.icon_beside(&path)?;
    let name = plan.manifest.file_name();
    Ok(AndroidPlan {
        apk: out
            .join(format!("{name}-android"))
            .join(format!("{name}.apk")),
        package: game.package.clone(),
        id,
        settings,
        icon,
    })
}

/// Builds the library and writes the APK `android` describes.
pub fn run(plan: &Plan, android: &AndroidPlan, workspace: &Path) -> Result<(), String> {
    // Before the long build: everything missing is cheap to report first.
    let tools = Toolchain::find()?;
    toolchain::check_rust_target(workspace)?;
    let key = Key::from_env()?;
    let version = version::Version::resolve(&android.settings, &android.package, workspace)?;
    let chosen = profile::chosen()?;

    println!(
        "building {}'s library for Android ({chosen} profile)…",
        android.package
    );
    let library = library::build(&tools, workspace, chosen, &android.package)?;
    let app = App {
        id: &android.id,
        label: android
            .settings
            .label
            .as_deref()
            .unwrap_or(&plan.manifest.name),
        orientation: android.settings.orientation,
        version_name: &version.name,
        version_code: version.code,
        icon: android.icon.is_some(),
        min_sdk: MIN_SDK,
        target_sdk: TARGET_SDK,
        library: &library.name,
    };

    // Beside the library, in cargo's own folder: whatever a failed run
    // leaves there is ours to empty, and `out` only ever sees a whole APK.
    let stage = library.stage(&plan.manifest.file_name())?;
    pack::run(plan, &stage.join(apk::PACK_ENTRY))?;
    for (from, entry) in library.entries(&tools)? {
        tool::copy(&from, &stage.join(entry))?;
    }
    let aligned = apk::assemble(&tools, &stage, &app, android.icon.as_deref())?;
    if let Some(folder) = android.apk.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|e| format!("could not create {}: {e}", folder.display()))?;
    }
    signing::sign(&tools, &key, &aligned, &android.apk)?;

    println!(
        "{} → {} ({} {} ({}), signed with {}; `adb install -r` it, see docs/ANDROID.md)",
        plan.manifest.name,
        android.apk.display(),
        app.id,
        app.version_name,
        app.version_code,
        key.describe(),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::dist;

    fn planned(manifest: &str) -> Result<AndroidPlan, String> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(manifest);
        let native = dist::plan(&path, Path::new("out")).expect("plans");
        plan(&native, &path, Path::new("out"))
    }

    #[test]
    fn a_game_without_settings_gets_an_id_of_its_package() {
        let android = planned("platformer.build.ron").expect("plans");
        assert_eq!(
            android.apk,
            Path::new("out/Fanalor Platformer-android/Fanalor Platformer.apk")
        );
        assert_eq!(android.package, "platformer");
        assert_eq!(android.id, "dev.fanalor.platformer");
        assert_eq!(android.settings, Settings::default());
        assert_eq!(android.icon, None);
    }

    #[test]
    fn a_scene_build_has_no_library_to_ship() {
        let error = planned("build.ron").expect_err("refused");
        assert!(error.contains("game: (package"), "{error}");
    }
}
