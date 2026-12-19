//! The members the rules read: every folder the root manifest's
//! `[workspace] members` names (globs expanded, `exclude` left out) that
//! holds a `Cargo.toml`, each with its Rust files. Build output, hidden
//! folders and `node_modules` are not walked, nor `new-game`'s template,
//! whose files are not Rust until a game is made from them. A folder that
//! cannot be read is an error, never a member or a file quietly missed;
//! a symbolic link is followed, once.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use toml_edit::DocumentMut;

use super::krate::Crate;

/// Folders never walked, by name.
const SKIPPED: [&str; 2] = ["target", "node_modules"];

/// The template `cargo xtask new-game` fills in, from the root.
const TEMPLATE: &str = "crates/fanalor-build/template";

/// Every member under `root`, sorted by folder; an error when there is
/// none.
pub fn members(root: &Path) -> Result<Vec<Crate>, String> {
    let (patterns, excluded) = workspace_lists(root)?;
    let mut dirs = Vec::new();
    for pattern in &patterns {
        let found = expand(root, pattern)?;
        if found.is_empty() {
            return Err(format!(
                "Cargo.toml: member pattern `{pattern}` names no folder"
            ));
        }
        dirs.extend(found);
    }
    dirs.retain(|dir| !excluded.contains(dir) && root.join(dir).join("Cargo.toml").is_file());
    dirs.sort();
    dirs.dedup();
    if dirs.is_empty() {
        return Err("Cargo.toml: the workspace has no members".to_owned());
    }
    let mut members = Vec::new();
    for dir in dirs {
        let manifest = std::fs::read_to_string(root.join(&dir).join("Cargo.toml"))
            .map_err(|e| format!("cannot read {dir}/Cargo.toml: {e}"))?;
        let mut sources = Vec::new();
        let mut seen = HashSet::new();
        walk(root, &dir, "", &mut sources, &mut seen)?;
        members.push(Crate::new(&dir, manifest, sources)?);
    }
    Ok(members)
}

/// The root manifest's `[workspace] members` and `exclude`, trailing `/`
/// taken off.
fn workspace_lists(root: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    let text = std::fs::read_to_string(root.join("Cargo.toml"))
        .map_err(|e| format!("cannot read Cargo.toml: {e}"))?;
    let document: DocumentMut = text
        .strip_prefix('\u{feff}')
        .unwrap_or(&text)
        .parse()
        .map_err(|e| format!("Cargo.toml: {e}"))?;
    let workspace = document
        .get("workspace")
        .ok_or("Cargo.toml has no [workspace]")?;
    let list = |key: &str| -> Result<Vec<String>, String> {
        let Some(item) = workspace.get(key) else {
            return Ok(Vec::new());
        };
        let array = item
            .as_array()
            .ok_or(format!("Cargo.toml: workspace.{key} is not a list"))?;
        array
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .map(|path| path.trim_end_matches('/').to_owned())
                    .ok_or(format!("Cargo.toml: workspace.{key} holds a non-string"))
            })
            .collect()
    };
    Ok((list("members")?, list("exclude")?))
}

/// The folders under `root` that `pattern` names, `*` matching any run of
/// characters within one path component.
fn expand(root: &Path, pattern: &str) -> Result<Vec<String>, String> {
    let mut found = vec![String::new()];
    for part in pattern.split('/') {
        let mut next = Vec::new();
        for base in &found {
            if !part.contains('*') {
                next.push(join(base, part));
                continue;
            }
            for name in names_in(root, base)? {
                if wildcard(part, &name) && root.join(join(base, &name)).is_dir() {
                    next.push(join(base, &name));
                }
            }
        }
        found = next;
    }
    found.retain(|dir| root.join(dir).is_dir());
    Ok(found)
}

/// The names of the entries in `root/dir`; an error when one cannot be read
/// or is not UTF-8.
fn names_in(root: &Path, dir: &str) -> Result<Vec<String>, String> {
    let shown = if dir.is_empty() { "." } else { dir };
    let entries =
        std::fs::read_dir(root.join(dir)).map_err(|e| format!("cannot read {shown}: {e}"))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("cannot read {shown}: {e}"))?;
        let name = entry.file_name();
        let name = name
            .to_str()
            .ok_or(format!("{shown}: a name that is not UTF-8: {name:?}"))?;
        names.push(name.to_owned());
    }
    names.sort();
    Ok(names)
}

/// `name` under `dir`, both from the root.
fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

/// Whether `text` matches `pattern`, where `*` is any run of characters.
fn wildcard(pattern: &str, text: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == text,
        Some((head, rest)) => text.strip_prefix(head).is_some_and(|text| {
            (0..=text.len())
                .filter(|&at| text.is_char_boundary(at))
                .any(|at| wildcard(rest, &text[at..]))
        }),
    }
}

/// Adds every `.rs` file under `root/dir/local` to `sources`, as its path
/// from `dir` and its text. A link is followed to what it names; `seen`
/// holds the folders already walked, so a link back up is walked once.
fn walk(
    root: &Path,
    dir: &str,
    local: &str,
    sources: &mut Vec<(String, String)>,
    seen: &mut HashSet<PathBuf>,
) -> Result<(), String> {
    let folder = join(dir, local);
    if folder == TEMPLATE {
        return Ok(());
    }
    let real = root
        .join(&folder)
        .canonicalize()
        .map_err(|e| format!("cannot read {folder}: {e}"))?;
    if !seen.insert(real) {
        return Ok(());
    }
    for name in names_in(root, &folder)? {
        if name.starts_with('.') || SKIPPED.contains(&name.as_str()) {
            continue;
        }
        let path = join(local, &name);
        // `metadata` follows a link, so a linked file or folder is read as
        // what it names; a dangling link is an error.
        let kind = std::fs::metadata(root.join(&folder).join(&name))
            .map_err(|e| format!("cannot read {folder}/{name}: {e}"))?;
        if kind.is_dir() {
            walk(root, dir, &path, sources, seen)?;
        } else if kind.is_file() && name.ends_with(".rs") {
            let text = std::fs::read_to_string(root.join(&folder).join(&name))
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

    /// A root manifest as the repository's, with a BOM.
    const WORKSPACE: &str = "\u{feff}[workspace]\nmembers = [\"crates/*\", \"games/*\"]\n";

    /// A root manifest whose members are all under `crates/`.
    const CRATES: &str = "[workspace]\nmembers = [\"crates/*\"]\n";

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("folders");
        std::fs::write(path, text).expect("writes");
    }

    #[test]
    fn members_are_the_folders_with_a_manifest_and_their_rust_files() {
        let root = Scratch::new("conventions-tree");
        write(&root, "Cargo.toml", WORKSPACE);
        write(&root, "crates/a/Cargo.toml", "[package]\nname = \"a\"\n");
        write(&root, "crates/a/src/lib.rs", "//! A.\n");
        write(&root, "crates/a/src/notes.md", "not Rust");
        write(&root, "crates/a/target/debug/build/x.rs", "");
        write(&root, "crates/a/web/node_modules/y.rs", "");
        write(&root, "crates/a/.hidden/z.rs", "");
        write(
            &root,
            "crates/fanalor-build/Cargo.toml",
            "[package]\nname = \"fanalor-build\"\n",
        );
        write(&root, "crates/fanalor-build/src/lib.rs", "//! Tasks.\n");
        write(&root, "crates/fanalor-build/template/lib.rs", "");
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
                    "crates/fanalor-build".to_owned(),
                    vec!["crates/fanalor-build/src/lib.rs".to_owned()]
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
        write(&root, "Cargo.toml", CRATES);
        write(&root, "crates/a/Cargo.toml", "[package\n");
        let error = members(&root).expect_err("does not parse");
        assert!(error.starts_with("crates/a/Cargo.toml: "), "{error}");
    }

    #[test]
    fn members_follow_the_root_manifests_list_and_exclude() {
        let root = Scratch::new("conventions-tree");
        write(
            &root,
            "Cargo.toml",
            "[workspace]\nmembers = [\"tools/one\", \"libs/*-kit/\"]\nexclude = [\"libs/old-kit\"]\n",
        );
        for dir in ["tools/one", "libs/a-kit", "libs/old-kit", "libs/other"] {
            write(
                &root,
                &format!("{dir}/Cargo.toml"),
                "[package]\nname = \"x\"\n",
            );
        }
        let dirs: Vec<String> = members(&root)
            .expect("reads")
            .into_iter()
            .map(|member| member.dir)
            .collect();
        assert_eq!(dirs, ["libs/a-kit", "tools/one"]);
    }

    #[test]
    fn no_members_or_a_missing_folder_is_an_error() {
        let root = Scratch::new("conventions-tree");
        let error = members(&root).expect_err("no manifest");
        assert!(error.starts_with("cannot read Cargo.toml"), "{error}");
        write(&root, "Cargo.toml", "[workspace]\nmembers = []\n");
        let error = members(&root).expect_err("no members");
        assert!(error.contains("no members"), "{error}");
        write(&root, "Cargo.toml", WORKSPACE);
        let error = members(&root).expect_err("no crates/");
        assert!(error.starts_with("cannot read crates: "), "{error}");
        std::fs::create_dir_all(root.join("crates")).expect("folder");
        std::fs::create_dir_all(root.join("games")).expect("folder");
        let error = members(&root).expect_err("an empty crates/");
        assert!(error.contains("`crates/*` names no folder"), "{error}");
        write(&root, "crates/loose/README.md", "no manifest");
        write(&root, "games/g/README.md", "no manifest");
        let error = members(&root).expect_err("no manifests");
        assert!(error.contains("no members"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_followed_once_and_a_dangling_one_is_an_error() {
        let root = Scratch::new("conventions-tree");
        write(&root, "Cargo.toml", CRATES);
        write(&root, "crates/a/Cargo.toml", "[package]\nname = \"a\"\n");
        write(&root, "crates/a/src/lib.rs", "//! A.\n");
        write(&root, "shared/util.rs", "");
        std::os::unix::fs::symlink(
            root.join("shared/util.rs"),
            root.join("crates/a/src/util.rs"),
        )
        .expect("links");
        std::os::unix::fs::symlink(root.join("crates/a/src"), root.join("crates/a/src/again"))
            .expect("links");
        let member = members(&root).expect("reads").remove(0);
        let mut files: Vec<String> = member.files.iter().map(|f| f.local.clone()).collect();
        files.sort();
        assert_eq!(files, ["src/lib.rs", "src/util.rs"]);
        std::os::unix::fs::symlink(root.join("gone.rs"), root.join("crates/a/src/gone.rs"))
            .expect("links");
        let error = members(&root).expect_err("dangling");
        assert!(error.contains("crates/a/src/gone.rs"), "{error}");
    }
}
