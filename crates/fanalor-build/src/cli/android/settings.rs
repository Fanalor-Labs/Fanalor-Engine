//! `android.ron`: what only an Android build needs to know of a game.
//!
//! A file of its own beside the build manifest rather than a field of
//! `Manifest`: that is a public struct a game can write out whole, so a
//! field more would break it within 0.6 (decision 173b). Optional, and so
//! is everything in it but the version.

use std::path::{Path, PathBuf};

use fanalor_player::MANIFEST_FILE;

/// The settings' file name beside a `build.ron`; `x.build.ron` has
/// `x.android.ron`.
const SETTINGS_FILE: &str = "android.ron";

/// The format version this build reads.
const VERSION: u32 = 1;

/// How the game's window is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize)]
pub enum Orientation {
    /// Wide, whichever way up the phone is.
    #[default]
    Landscape,
    /// Tall, whichever way up the phone is.
    Portrait,
    /// However the player holds and locks it.
    Any,
}

/// An `android.ron`.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// The format version; must equal [`VERSION`].
    pub version: u32,
    /// The application id, `com.studio.game`: what Android and its stores
    /// know the game by, for good.
    #[serde(default)]
    pub id: Option<String>,
    /// The name under the icon; the manifest's when left out.
    #[serde(default)]
    pub label: Option<String>,
    /// How the window is held.
    #[serde(default)]
    pub orientation: Orientation,
    /// The version players see; the package's when left out.
    #[serde(default)]
    pub version_name: Option<String>,
    /// The number an update must not lower; made from the version when
    /// left out.
    #[serde(default)]
    pub version_code: Option<u32>,
    /// A square PNG, relative to this file.
    #[serde(default)]
    pub icon: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            id: None,
            label: None,
            orientation: Orientation::default(),
            version_name: None,
            version_code: None,
            icon: None,
        }
    }
}

/// Where the settings of the build manifest at `manifest` are.
pub fn path_beside(manifest: &Path) -> PathBuf {
    let name = manifest
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let prefix = name
        .strip_suffix(MANIFEST_FILE)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{}.", name.strip_suffix(".ron").unwrap_or(&name)));
    manifest.with_file_name(format!("{prefix}{SETTINGS_FILE}"))
}

impl Settings {
    /// Reads the settings at `path`; the defaults when there is no such
    /// file.
    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_ron(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("could not read {}: {e}", path.display())),
        }
    }

    fn from_ron(text: &str) -> Result<Self, String> {
        let settings: Self = ron::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
            .from_str(text)
            .map_err(|e| e.to_string())?;
        if settings.version != VERSION {
            return Err(format!(
                "version {} (this build reads {VERSION})",
                settings.version
            ));
        }
        Ok(settings)
    }

    /// The application id: the one given, or `dev.fanalor.<package>`.
    pub fn id_for(&self, package: &str) -> Result<String, String> {
        let id = match &self.id {
            Some(id) => id.clone(),
            None => format!("dev.fanalor.{}", package.replace('-', "_")),
        };
        if is_application_id(&id) {
            Ok(id)
        } else {
            Err(format!(
                "`{id}` is not an Android application id: two or more parts between dots, \
                 each a letter and then letters, digits and `_`; set `id` in {SETTINGS_FILE}"
            ))
        }
    }

    /// The icon, for settings read from `path`.
    pub fn icon_beside(&self, path: &Path) -> Result<Option<PathBuf>, String> {
        let Some(icon) = &self.icon else {
            return Ok(None);
        };
        let found = path.with_file_name("").join(icon);
        if !found.is_file() {
            return Err(format!("the icon {} is not there", found.display()));
        }
        let png = found
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("png"));
        if png {
            Ok(Some(found))
        } else {
            Err(format!("the icon {} is not a PNG", found.display()))
        }
    }
}

/// Whether Android takes `id` as an application id.
fn is_application_id(id: &str) -> bool {
    id.contains('.')
        && id.split('.').all(|part| {
            part.starts_with(|c: char| c.is_ascii_alphabetic())
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_manifest_has_settings_of_its_own_beside_it() {
        for (manifest, settings) in [
            ("game/build.ron", "game/android.ron"),
            ("platformer.build.ron", "platformer.android.ron"),
            ("demo.ron", "demo.android.ron"),
        ] {
            assert_eq!(path_beside(Path::new(manifest)), Path::new(settings));
        }
    }

    #[test]
    fn settings_are_read_and_a_misspelt_one_is_refused() {
        let settings = Settings::from_ron(
            r#"(version: 1, id: "com.studio.sky", orientation: Portrait, version_code: 7)"#,
        )
        .expect("reads");
        assert_eq!(settings.id_for("sky"), Ok("com.studio.sky".to_owned()));
        assert_eq!(settings.orientation, Orientation::Portrait);
        assert_eq!(settings.version_code, Some(7));
        assert_eq!(settings.label, None);

        assert!(Settings::from_ron(r#"(version: 1, lable: "Sky")"#).is_err());
        assert!(Settings::from_ron("(version: 2)").is_err());
    }

    #[test]
    fn no_file_is_the_defaults_and_a_missing_icon_an_error() {
        let dir = fanalor_testkit::Scratch::new("fanalor-android-settings");
        let path = dir.join(SETTINGS_FILE);
        assert_eq!(Settings::load(&path), Ok(Settings::default()));

        std::fs::write(&path, r#"(version: 1, icon: "icon.png")"#).expect("writes");
        let settings = Settings::load(&path).expect("reads");
        assert!(settings.icon_beside(&path).is_err());
        std::fs::write(dir.join("icon.png"), "png").expect("writes");
        assert_eq!(settings.icon_beside(&path), Ok(Some(dir.join("icon.png"))));
    }

    #[test]
    fn an_id_is_made_from_the_package_or_refused() {
        let settings = Settings::default();
        assert_eq!(
            settings.id_for("sky-rift"),
            Ok("dev.fanalor.sky_rift".to_owned())
        );
        assert!(settings.id_for("_sky").is_err());
        for id in ["sky", "com..sky", "com.2sky", "com.sky-rift", "com.sky\"/>"] {
            assert!(!is_application_id(id), "{id}");
        }
    }
}
