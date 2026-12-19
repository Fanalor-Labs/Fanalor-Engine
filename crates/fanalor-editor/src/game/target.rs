//! Where a build of the game lands, and which library it made: beside the
//! editor's executable, where the editor loads it from.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Where cargo puts what it builds for the editor at `exe`, and how it is
/// asked for that profile: `<target>/<profile>/<exe>` gives `<target>`,
/// and `debug` nothing (the dev profile), `release` `--release`, any other
/// `--profile <it>`. The game is built there, whatever `CARGO_TARGET_DIR`
/// the editor was started with: the library is loaded from beside the
/// executable, and a build anywhere else would leave the old one there.
pub(crate) fn target_of(exe: &Path) -> Result<(PathBuf, Vec<String>), String> {
    let profile_dir = exe
        .parent()
        .ok_or_else(|| format!("{} is in no folder", exe.display()))?;
    let target = profile_dir
        .parent()
        .ok_or_else(|| format!("{} is in no target folder", exe.display()))?;
    let profile = profile_dir
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("{} names no profile", profile_dir.display()))?;
    let args = match profile {
        "debug" => Vec::new(),
        "release" => vec!["--release".to_owned()],
        other => vec!["--profile".to_owned(), other.to_owned()],
    };
    Ok((target.to_path_buf(), args))
}

/// The game's library a build made, from cargo's JSON messages
/// (`--message-format=json-render-diagnostics`): the file named `file` of
/// the artifact of `package`'s library — built or found fresh.
pub(crate) fn built_library(messages: &str, package: &str, file: &OsStr) -> Option<PathBuf> {
    let krate = package.replace('-', "_");
    messages
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|message| message["reason"] == "compiler-artifact")
        .filter(|message| message["target"]["name"].as_str() == Some(krate.as_str()))
        .flat_map(|message| {
            message["filenames"]
                .as_array()
                .map(|files| {
                    files
                        .iter()
                        .filter_map(|f| f.as_str().map(PathBuf::from))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
        .find(|path| path.file_name() == Some(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_editor_s_target_folder_and_profile_are_where_its_executable_is() {
        let cases: [(&str, &str, &[&str]); 3] = [
            ("/t/debug/my-game-editor", "/t", &[]),
            ("/t/release/my-game-editor", "/t", &["--release"]),
            (
                "/w/target/dist/fanalor-editor",
                "/w/target",
                &["--profile", "dist"],
            ),
        ];
        for (exe, target, args) in cases {
            let (dir, profile) = target_of(Path::new(exe)).expect(exe);
            assert_eq!(dir, PathBuf::from(target), "{exe}");
            assert_eq!(profile, args, "{exe}");
        }
        assert!(target_of(Path::new("/editor")).is_err());
    }

    #[test]
    fn the_library_is_read_from_cargo_s_artifact_messages() {
        let messages = [
            r#"{"reason":"compiler-artifact","target":{"name":"fanalor_core","kind":["lib"]},"filenames":["/t/debug/libfanalor_core.rlib"],"fresh":true}"#,
            r#"{"reason":"compiler-artifact","target":{"name":"my_game","kind":["cdylib","rlib"]},"filenames":["/elsewhere/debug/libmy_game.so","/elsewhere/debug/libmy_game.rlib"],"fresh":false}"#,
            r#"{"reason":"compiler-artifact","target":{"name":"my-game","kind":["bin"]},"filenames":["/elsewhere/debug/my-game"],"fresh":false}"#,
            "not json",
            r#"{"reason":"build-finished","success":true}"#,
        ]
        .join("\n");
        assert_eq!(
            built_library(&messages, "my-game", OsStr::new("libmy_game.so")),
            Some(PathBuf::from("/elsewhere/debug/libmy_game.so"))
        );
        assert_eq!(
            built_library(&messages, "other", OsStr::new("libother.so")),
            None
        );
    }
}
