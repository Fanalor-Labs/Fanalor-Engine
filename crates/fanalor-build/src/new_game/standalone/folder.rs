//! Where a standalone game may go, and how a folder is written into its
//! manifest.

use std::path::{Component, Path, PathBuf};

/// `path` made absolute against the working directory, its `.` and `..`
/// resolved by name — never `\\?\`-prefixed, as `canonicalize` makes a
/// Windows path, and without following links.
pub fn absolute(path: &Path) -> Result<PathBuf, String> {
    let absolute =
        std::path::absolute(path).map_err(|e| format!("cannot place {}: {e}", path.display()))?;
    let mut out = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    Ok(out)
}

/// Refuses `dir` inside the engine's repository at `engine_root`: under
/// its `games/*` it would be a member of the engine's workspace, and
/// anywhere in it a repository inside the engine's. A game of its own goes
/// beside the engine.
pub fn outside(dir: &Path, engine_root: &Path) -> Result<(), String> {
    let (dir, root) = (absolute(dir)?, absolute(engine_root)?);
    if dir.starts_with(&root) {
        let name = dir.file_name().map_or_else(
            || "my-game".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        return Err(format!(
            "{} is inside the engine's repository ({}): a game of its own is a repository of its own — make it beside the engine, as ../{name}",
            dir.display(),
            root.display()
        ));
    }
    Ok(())
}

/// `path` as a manifest's `path = "…"` names it: `/` between its parts on
/// every system, and Windows' verbatim prefix taken off (`\\?\D:\x` is
/// `D:/x`, `\\?\UNC\host\share` is `//host/share`) — cargo reads neither
/// prefixed form back.
pub fn toml_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    let text = if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else if let Some(local) = text.strip_prefix(r"\\?\") {
        local.to_owned()
    } else {
        text.into_owned()
    };
    text.replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_windows_path_is_written_with_slashes_and_no_verbatim_prefix() {
        let cases = [
            (
                r"\\?\D:\Games\Fanalor-Engine\crates\fanalor-core",
                "D:/Games/Fanalor-Engine/crates/fanalor-core",
            ),
            (r"D:\Games\Fanalor-Engine", "D:/Games/Fanalor-Engine"),
            (r"\\?\UNC\server\share\engine", "//server/share/engine"),
            (
                "/home/me/engine/crates/fanalor-core",
                "/home/me/engine/crates/fanalor-core",
            ),
        ];
        for (path, written) in cases {
            assert_eq!(toml_path(Path::new(path)), written, "{path}");
        }
    }

    #[test]
    fn a_relative_path_is_made_absolute_by_name() {
        let here = std::env::current_dir().expect("a working directory");
        let parent = here.parent().expect("a parent").to_path_buf();
        assert_eq!(
            absolute(Path::new("../x/./y")).expect("placed"),
            parent.join("x/y")
        );
        assert!(!absolute(Path::new("."))
            .expect("placed")
            .to_string_lossy()
            .contains(r"\\?\"));
    }

    #[test]
    fn a_game_inside_the_engine_s_repository_is_refused() {
        let engine = Path::new("/w/engine");
        for inside in [
            "/w/engine/games/my-game",
            "/w/engine/my-game",
            "/w/engine/x/../games/y",
        ] {
            let refused = outside(Path::new(inside), engine).expect_err(inside);
            assert!(refused.contains("beside the engine"), "{refused}");
        }
        for beside in ["/w/my-game", "/w/engine-games/x", "/w/engine/../my-game"] {
            assert_eq!(outside(Path::new(beside), engine), Ok(()), "{beside}");
        }
    }
}
