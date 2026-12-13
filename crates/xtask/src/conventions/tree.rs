//! The members the rules read: every folder with a `Cargo.toml` directly
//! under `crates/` and `games/`, each with its Rust files. Build output,
//! hidden folders and `node_modules` are not walked, nor `new-game`'s
//! template, whose files are not Rust until a game is made from them.

use std::path::Path;

use super::krate::Crate;

/// The folders whose children are members.
pub const MEMBER_FOLDERS: [&str; 2] = ["crates", "games"];

/// Folders never walked, by name.
const SKIPPED: [&str; 2] = ["target", "node_modules"];

/// The template `cargo xtask new-game` fills in, from the root.
const TEMPLATE: &str = "crates/xtask/template";

/// Every member under `root`, sorted by folder.
pub fn members(root: &Path) -> Result<Vec<Crate>, String> {
    let mut members = Vec::new();
    for parent in MEMBER_FOLDERS {
        let Ok(entries) = std::fs::read_dir(root.join(parent)) else {
            continue;
        };
        let mut dirs: Vec<String> = entries
            .flatten()
            .filter(|entry| entry.path().join("Cargo.toml").is_file())
            .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
            .collect();
        dirs.sort();
        for dir in dirs {
            let dir = format!("{parent}/{dir}");
            let manifest = std::fs::read_to_string(root.join(&dir).join("Cargo.toml"))
                .map_err(|e| format!("cannot read {dir}/Cargo.toml: {e}"))?;
            let mut sources = Vec::new();
            walk(root, &dir, "", &mut sources)?;
            members.push(Crate::new(&dir, manifest, sources)?);
        }
    }
    Ok(members)
}

/// Adds every `.rs` file under `root/dir/local` to `sources`, as its path
/// from `dir` and its text.
fn walk(
    root: &Path,
    dir: &str,
    local: &str,
    sources: &mut Vec<(String, String)>,
) -> Result<(), String> {
    let folder = if local.is_empty() {
        dir.to_owned()
    } else {
        format!("{dir}/{local}")
    };
    if folder == TEMPLATE {
        return Ok(());
    }
    let entries =
        std::fs::read_dir(root.join(&folder)).map_err(|e| format!("cannot read {folder}: {e}"))?;
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if name.starts_with('.') || SKIPPED.contains(&name.as_str()) {
            continue;
        }
        let path = if local.is_empty() {
            name.clone()
        } else {
            format!("{local}/{name}")
        };
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            walk(root, dir, &path, sources)?;
        } else if kind.is_file() && name.ends_with(".rs") {
            let text = std::fs::read_to_string(entry.path())
                .map_err(|e| format!("cannot read {folder}/{name}: {e}"))?;
            sources.push((path, text));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_testkit::Scratch;

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("folders");
        std::fs::write(path, text).expect("writes");
    }

    #[test]
    fn members_are_the_folders_with_a_manifest_and_their_rust_files() {
        let root = Scratch::new("conventions-tree");
        write(&root, "crates/a/Cargo.toml", "[package]\nname = \"a\"\n");
        write(&root, "crates/a/src/lib.rs", "//! A.\n");
        write(&root, "crates/a/src/notes.md", "not Rust");
        write(&root, "crates/a/target/debug/build/x.rs", "");
        write(&root, "crates/a/web/node_modules/y.rs", "");
        write(&root, "crates/a/.hidden/z.rs", "");
        write(
            &root,
            "crates/xtask/Cargo.toml",
            "[package]\nname = \"xtask\"\n",
        );
        write(&root, "crates/xtask/src/main.rs", "//! Tasks.\n");
        write(&root, "crates/xtask/template/lib.rs", "");
        write(&root, "crates/loose/README.md", "no manifest");
        write(&root, "games/g/Cargo.toml", "[package]\nname = \"g\"\n");
        write(&root, "games/g/tests/play.rs", "");
        let members = members(&root).expect("reads");
        let found: Vec<(String, Vec<String>)> = members
            .iter()
            .map(|member| {
                let files = member.files.iter().map(|f| f.path.clone()).collect();
                (member.dir.clone(), files)
            })
            .collect();
        assert_eq!(
            found,
            [
                (
                    "crates/a".to_owned(),
                    vec!["crates/a/src/lib.rs".to_owned()]
                ),
                (
                    "crates/xtask".to_owned(),
                    vec!["crates/xtask/src/main.rs".to_owned()]
                ),
                (
                    "games/g".to_owned(),
                    vec!["games/g/tests/play.rs".to_owned()]
                ),
            ]
        );
    }

    #[test]
    fn a_manifest_that_does_not_parse_is_an_error() {
        let root = Scratch::new("conventions-tree");
        write(&root, "crates/a/Cargo.toml", "[package\n");
        let error = members(&root).expect_err("does not parse");
        assert!(error.starts_with("crates/a/Cargo.toml: "), "{error}");
    }
}
