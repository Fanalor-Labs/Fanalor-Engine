//! The two versions of an APK: the name players read and the number an
//! update must not lower.

use std::path::Path;
use std::process::Command;

use serde::Deserialize;

use super::settings::Settings;
use super::tool;

/// The largest version code Google Play takes.
const MAX_CODE: u32 = 2_100_000_000;

/// An APK's version.
#[derive(Debug, PartialEq, Eq)]
pub struct Version {
    /// `versionName`: text, for people.
    pub name: String,
    /// `versionCode`: Android refuses to install a lower one over a higher.
    pub code: u32,
}

/// What `cargo metadata --no-deps` says, as far as versions go.
#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    version: String,
}

impl Version {
    /// What `settings` gives, the rest from `package`'s own version in
    /// `workspace`.
    pub fn resolve(settings: &Settings, package: &str, workspace: &Path) -> Result<Self, String> {
        let name = match &settings.version_name {
            Some(name) => name.clone(),
            None => package_version(package, workspace)?,
        };
        let code = match settings.version_code {
            Some(code) if (1..=MAX_CODE).contains(&code) => code,
            Some(code) => {
                return Err(format!(
                    "version_code {code} in android.ron: Android takes 1 to {MAX_CODE}"
                ))
            }
            None => code_of(&name).ok_or(format!(
                "no version code can be made from the version `{name}` \
                 (`x.y.z`, y and z under 1000); set `version_code` in android.ron"
            ))?,
        };
        Ok(Self { name, code })
    }
}

/// `x.y.z` as a number that grows with it: x millions, y thousands, z.
/// `y` and `z` may be left out; a pre-release has its release's code.
/// `None` for anything else.
fn code_of(name: &str) -> Option<u32> {
    let numbers = name.split(['-', '+']).next()?;
    let mut parts = numbers.split('.');
    let mut next = |limit: u32| match parts.next() {
        Some(part) => part.parse::<u32>().ok().filter(|&n| n < limit),
        None => Some(0),
    };
    let (major, minor, patch) = (next(MAX_CODE / 1_000_000)?, next(1000)?, next(1000)?);
    if parts.next().is_some() {
        return None;
    }
    // Android takes no 0, which only 0.0.0 makes.
    Some((major * 1_000_000 + minor * 1000 + patch).max(1))
}

/// The version of the workspace's `package`.
fn package_version(package: &str, workspace: &Path) -> Result<String, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command
        .current_dir(workspace)
        .args(["metadata", "--format-version", "1", "--no-deps"]);
    let json = tool::run(&mut command, "cargo metadata")?;
    let metadata: Metadata = serde_json::from_str(&json)
        .map_err(|e| format!("could not read cargo metadata's answer: {e}"))?;
    metadata
        .packages
        .into_iter()
        .find(|found| found.name == package)
        .map(|found| found.version)
        .ok_or(format!("the workspace has no package `{package}`"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_grows_with_its_version() {
        assert_eq!(code_of("0.6.4"), Some(6_004));
        assert_eq!(code_of("1.2.3"), Some(1_002_003));
        assert_eq!(code_of("1.2"), Some(1_002_000));
        assert_eq!(code_of("1.2.3-beta.1"), Some(1_002_003));
        assert_eq!(code_of("0.0.0"), Some(1));
        assert!(code_of("0.9.999") < code_of("0.10.0"));
        assert!(code_of("0.999.999") < code_of("1.0.0"));
        for name in ["", "beta", "1.2.3.4", "1.1000.0", "2100.0.0", "1..2"] {
            assert_eq!(code_of(name), None, "{name}");
        }
    }

    #[test]
    fn the_package_s_own_version_is_the_default() {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let version =
            Version::resolve(&Settings::default(), "fanalor-build", &workspace).expect("resolves");
        assert_eq!(version.name, env!("CARGO_PKG_VERSION"));
        assert!(Version::resolve(&Settings::default(), "no-such", &workspace).is_err());
    }

    #[test]
    fn what_the_settings_give_wins_within_what_android_takes() {
        let mut settings = Settings {
            version_name: Some("Spring".to_owned()),
            ..Settings::default()
        };
        let nowhere = Path::new("no/workspace/is/asked");
        assert!(Version::resolve(&settings, "sky", nowhere).is_err());
        settings.version_code = Some(12);
        assert_eq!(
            Version::resolve(&settings, "sky", nowhere),
            Ok(Version {
                name: "Spring".to_owned(),
                code: 12
            })
        );
        settings.version_code = Some(0);
        assert!(Version::resolve(&settings, "sky", nowhere).is_err());
    }
}
