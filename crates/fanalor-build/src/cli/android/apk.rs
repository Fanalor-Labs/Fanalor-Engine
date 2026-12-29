//! Putting an APK together: the manifest linked, the files added, all of
//! it aligned. `signing.rs` finishes it.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::manifest::App;
use super::tool;
use super::toolchain::Toolchain;

/// The pack's place in an APK, where the engine opens it; the staging
/// folder has the APK's own layout.
pub const PACK_ENTRY: &str = "assets/game.pak";

/// The icon's place, by the size a launcher draws largest; Android scales
/// it down for the rest.
const ICON_ENTRY: &str = "res/mipmap-xxxhdpi/icon.png";

/// Makes the APK of `app` from the pack and the libraries in `stage`, and
/// gives back where it is, aligned and not signed yet.
pub fn assemble(
    tools: &Toolchain,
    stage: &Path,
    app: &App,
    icon: Option<&Path>,
) -> Result<PathBuf, String> {
    let manifest = stage.join("AndroidManifest.xml");
    std::fs::write(&manifest, app.xml())
        .map_err(|e| format!("could not write the Android manifest: {e}"))?;
    let resources = match icon {
        Some(icon) => {
            tool::copy(icon, &stage.join(ICON_ENTRY))?;
            let compiled = stage.join("resources.zip");
            // It reads the kind of resource from the folder's name, split
            // at the host's own separator.
            let entry: PathBuf = ICON_ENTRY.split('/').collect();
            tool::run(
                Command::new(&tools.aapt2)
                    .current_dir(stage)
                    .args(["compile", "-o", "resources.zip"])
                    .arg(entry),
                "aapt2 compile (the icon)",
            )?;
            Some(compiled)
        }
        None => None,
    };

    let linked = stage.join("linked.apk");
    tool::run(
        Command::new(&tools.aapt2)
            .args(["link", "-o"])
            .arg(&linked)
            .arg("--manifest")
            .arg(&manifest)
            .arg("-I")
            .arg(&tools.android_jar)
            .args(resources),
        "aapt2 link",
    )?;
    // Entries are named by the paths given, so it runs in the staging
    // folder, with `/` on every host.
    tool::run(
        Command::new(&tools.aapt)
            .current_dir(stage)
            .args(ADD_STORED)
            .arg(&linked)
            .args(entries(stage)?),
        "aapt add",
    )?;
    let aligned = stage.join("aligned.apk");
    tool::run(
        Command::new(&tools.zipalign)
            .args(ALIGN)
            .arg(&linked)
            .arg(&aligned),
        "zipalign",
    )?;
    Ok(aligned)
}

/// `aapt`'s arguments before the APK: add, compressing nothing (an empty
/// suffix is every file's). The pack and the libraries are mapped from the
/// APK, and Android refuses to install a compressed library that is not to
/// be extracted.
const ADD_STORED: [&str; 3] = ["add", "-0", ""];

/// `zipalign`'s before its two files: libraries on 16 KB pages, everything
/// else on 4 bytes.
const ALIGN: [&str; 4] = ["-f", "-P", "16", "4"];

/// Every file under `stage`'s `assets/` and `lib/`, as an APK names it.
fn entries(stage: &Path) -> Result<Vec<String>, String> {
    let mut entries = Vec::new();
    for folder in ["assets", "lib"] {
        let files = crate::cli::files::tree_files(&stage.join(folder))
            .map_err(|e| format!("could not list {}: {e}", stage.join(folder).display()))?;
        for file in files {
            let parts: Vec<_> = file
                .components()
                .map(|part| part.as_os_str().to_string_lossy())
                .collect();
            entries.push(format!("{folder}/{}", parts.join("/")));
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_player::PACK_FILE;

    #[test]
    fn the_pack_and_the_libraries_are_added_under_the_apk_s_names() {
        let stage = fanalor_testkit::Scratch::new("fanalor-apk-stage");
        for file in [PACK_ENTRY, "lib/arm64-v8a/libsky.so", "AndroidManifest.xml"] {
            let path = stage.join(file);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("folders");
            std::fs::write(path, "").expect("file");
        }
        assert_eq!(
            entries(&stage),
            Ok(vec![
                "assets/game.pak".to_owned(),
                "lib/arm64-v8a/libsky.so".to_owned()
            ])
        );
        assert_eq!(PACK_ENTRY, format!("assets/{PACK_FILE}"));
    }
}
