//! The key an APK is signed with, and signing it.
//!
//! Android installs nothing unsigned, and an update only with the key of
//! what it replaces. So a build without a key of its own is signed with
//! the debug key every Android tool shares, in the user's own folder: made
//! once, and the same from Android Studio and from here.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::tool;
use super::toolchain::Toolchain;

/// The variables that name a key of the game's own. The passwords go to
/// `apksigner` by the variables' names, never on a command line, where any
/// program could read them.
const KEYSTORE: &str = "FANALOR_ANDROID_KEYSTORE";
const ALIAS: &str = "FANALOR_ANDROID_KEY_ALIAS";
const STORE_PASSWORD: &str = "FANALOR_ANDROID_KEYSTORE_PASSWORD";
/// Left out when it is the keystore's, as `keytool` makes them.
const KEY_PASSWORD: &str = "FANALOR_ANDROID_KEY_PASSWORD";

/// The debug key's alias and password: Android's own convention, and no
/// secret.
const DEBUG_ALIAS: &str = "androiddebugkey";
const DEBUG_PASSWORD: &str = "android";

/// Which key signs a build.
#[derive(Debug, PartialEq)]
pub enum Key {
    /// The shared debug key, made on first use.
    Debug {
        /// `~/.android/debug.keystore`.
        keystore: PathBuf,
    },
    /// The game's own, from the environment.
    Own {
        /// The keystore file.
        keystore: PathBuf,
        /// The key's name in it.
        alias: String,
        /// Whether the key has a password of its own.
        key_password: bool,
    },
}

impl Key {
    /// The key this process's environment names, or the debug key.
    pub fn from_env() -> Result<Self, String> {
        Self::from(|key| std::env::var_os(key), std::env::home_dir())
    }

    /// [`from_env`](Self::from_env) with the variables and the user's
    /// folder given.
    fn from(env: impl Fn(&str) -> Option<OsString>, home: Option<PathBuf>) -> Result<Self, String> {
        let env = |key: &str| env(key).filter(|value| !value.is_empty());
        let Some(keystore) = env(KEYSTORE).map(PathBuf::from) else {
            // Half a key is a mistake: a debug-signed build that was meant
            // to ship would only be refused at the store.
            for key in [ALIAS, STORE_PASSWORD, KEY_PASSWORD] {
                if env(key).is_some() {
                    return Err(format!("{key} is set and {KEYSTORE} is not"));
                }
            }
            let folder = env("ANDROID_USER_HOME")
                .map(PathBuf::from)
                .or_else(|| home.map(|home| home.join(".android")))
                .ok_or(format!(
                    "no home folder to keep the debug key in; set {KEYSTORE}"
                ))?;
            return Ok(Self::Debug {
                keystore: folder.join("debug.keystore"),
            });
        };
        if !keystore.is_file() {
            return Err(format!("{KEYSTORE}: no keystore at {}", keystore.display()));
        }
        let alias = env(ALIAS)
            .ok_or(format!("{KEYSTORE} is set and {ALIAS} is not"))?
            .into_string()
            .map_err(|_| format!("{ALIAS} is not valid UTF-8"))?;
        if env(STORE_PASSWORD).is_none() {
            return Err(format!("{KEYSTORE} is set and {STORE_PASSWORD} is not"));
        }
        Ok(Self::Own {
            keystore,
            alias,
            key_password: env(KEY_PASSWORD).is_some(),
        })
    }

    /// The key, for the line a build ends with.
    pub fn describe(&self) -> &'static str {
        match self {
            Self::Debug { .. } => "the debug key",
            Self::Own { .. } => "your key",
        }
    }

    /// `apksigner sign`'s arguments that name the key.
    fn arguments(&self) -> Vec<OsString> {
        let (keystore, alias, store, key) = match self {
            Self::Debug { keystore } => {
                let password = format!("pass:{DEBUG_PASSWORD}");
                (keystore, DEBUG_ALIAS, password, None)
            }
            Self::Own {
                keystore,
                alias,
                key_password,
            } => (
                keystore,
                alias.as_str(),
                format!("env:{STORE_PASSWORD}"),
                key_password.then(|| format!("env:{KEY_PASSWORD}")),
            ),
        };
        let mut arguments: Vec<OsString> = vec![
            "--ks".into(),
            keystore.into(),
            "--ks-key-alias".into(),
            alias.into(),
            "--ks-pass".into(),
            store.into(),
        ];
        if let Some(key) = key {
            arguments.extend(["--key-pass".into(), key.into()]);
        }
        arguments
    }
}

/// Signs `aligned` with `key` into `apk`.
pub fn sign(tools: &Toolchain, key: &Key, aligned: &Path, apk: &Path) -> Result<(), String> {
    if let Key::Debug { keystore } = key {
        if !keystore.is_file() {
            make_debug_key(tools, keystore)?;
        }
    }
    tool::run(
        Command::new(&tools.apksigner)
            .arg("sign")
            .args(key.arguments())
            // Its signature is a second file, for installs over a cable
            // that start before the copy ends.
            .args(["--v4-signing-enabled", "false", "--out"])
            .arg(apk)
            .arg(aligned),
        "apksigner",
    )
    .map(drop)
}

/// Makes the debug key at `keystore`, as Android's own tools do.
fn make_debug_key(tools: &Toolchain, keystore: &Path) -> Result<(), String> {
    if let Some(folder) = keystore.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|e| format!("could not create {}: {e}", folder.display()))?;
    }
    println!("making a debug key at {}", keystore.display());
    tool::run(
        Command::new(&tools.keytool)
            .arg("-genkeypair")
            .arg("-keystore")
            .arg(keystore)
            .args(["-storepass", DEBUG_PASSWORD, "-keypass", DEBUG_PASSWORD])
            .args(["-alias", DEBUG_ALIAS])
            .args(["-dname", "CN=Android Debug,O=Android,C=US"])
            .args(["-keyalg", "RSA", "-keysize", "2048", "-validity", "10950"]),
        "keytool",
    )
    .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_with_no_key_is_signed_with_the_shared_debug_key() {
        let key = Key::from(|_| None, Some(PathBuf::from("home"))).expect("the debug key");
        let keystore = Path::new("home/.android/debug.keystore").to_path_buf();
        assert_eq!(key, Key::Debug { keystore });
        assert!(key.arguments().contains(&"pass:android".into()));
        assert!(Key::from(|_| None, None).is_err());
    }

    #[test]
    fn a_key_of_the_game_s_own_never_has_its_passwords_in_the_arguments() {
        let dir = fanalor_testkit::Scratch::new("fanalor-android-key");
        let keystore = dir.join("release.jks");
        std::fs::write(&keystore, "").expect("file");
        let key = Key::from(
            |name| match name {
                KEYSTORE => Some(keystore.clone().into()),
                ALIAS => Some("sky".into()),
                STORE_PASSWORD => Some("hunter2".into()),
                KEY_PASSWORD => Some("hunter3".into()),
                _ => None,
            },
            None,
        )
        .expect("a key");
        let arguments: Vec<OsString> = [
            "--ks".as_ref(),
            keystore.as_os_str(),
            "--ks-key-alias".as_ref(),
            "sky".as_ref(),
            "--ks-pass".as_ref(),
            "env:FANALOR_ANDROID_KEYSTORE_PASSWORD".as_ref(),
            "--key-pass".as_ref(),
            "env:FANALOR_ANDROID_KEY_PASSWORD".as_ref(),
        ]
        .map(ToOwned::to_owned)
        .into();
        assert_eq!(key.arguments(), arguments);
    }

    #[test]
    fn half_a_key_is_refused_rather_than_debug_signed() {
        let only = |set: &'static str| {
            Key::from(
                move |name| (name == set).then(|| "x".into()),
                Some(PathBuf::from("home")),
            )
        };
        for set in [ALIAS, STORE_PASSWORD, KEY_PASSWORD, KEYSTORE] {
            let error = only(set).expect_err(set);
            assert!(error.contains(KEYSTORE), "{error}");
            assert!(!error.contains("hunter"), "{error}");
        }
    }
}
