//! The workspace's members by package name, as the root manifest's
//! `[workspace] members` and `exclude` make them.

use toml_edit::{DocumentMut, Item};

use super::super::repo::{join, Repo};

/// Every member's package name, sorted: each folder a `members` pattern
/// names that holds a `Cargo.toml` with a `[package]`, but the `exclude`d.
pub fn names(repo: &Repo, manifest: &str) -> Result<Vec<String>, String> {
    let text = repo.read(manifest)?;
    let document: DocumentMut = text
        .parse()
        .map_err(|error| format!("{manifest}: {error}"))?;
    let workspace = document
        .get("workspace")
        .ok_or(format!("{manifest} has no [workspace]"))?;
    let list = |key: &str| -> Vec<String> {
        workspace
            .get(key)
            .and_then(Item::as_array)
            .map(|array| {
                array
                    .iter()
                    .filter_map(|value| value.as_str())
                    .map(|path| path.trim_end_matches('/').to_owned())
                    .collect()
            })
            .unwrap_or_default()
    };
    let excluded = list("exclude");
    let mut names = Vec::new();
    for pattern in list("members") {
        for dir in repo.glob_dirs(&pattern) {
            let member = join(&dir, "Cargo.toml");
            if excluded.contains(&dir) || !repo.is_file(&member) {
                continue;
            }
            let text = repo.read(&member)?;
            let document: DocumentMut =
                text.parse().map_err(|error| format!("{member}: {error}"))?;
            if let Some(name) = document
                .get("package")
                .and_then(|package| package.get("name"))
                .and_then(Item::as_str)
            {
                names.push(name.to_owned());
            }
        }
    }
    names.sort();
    names.dedup();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn members_are_the_named_folders_packages_but_the_excluded() {
        let scratch = fanalor_testkit::Scratch::new("fanalor-xtask-release-members");
        let write = |path: &str, text: &str| {
            let path = scratch.join(path);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("dirs");
            std::fs::write(path, text).expect("written");
        };
        write(
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/*\", \"tools/one\"]\nexclude = [\"crates/old\"]\n",
        );
        write("crates/b/Cargo.toml", "[package]\nname = \"bee\"\n");
        write("crates/a/Cargo.toml", "[package]\nname = \"ay\"\n");
        write("crates/old/Cargo.toml", "[package]\nname = \"old\"\n");
        write("crates/empty/README.md", "no manifest");
        write("tools/one/Cargo.toml", "[package]\nname = \"one\"\n");
        let found = names(&Repo::new(&scratch), "Cargo.toml").expect("reads");
        assert_eq!(found, ["ay", "bee", "one"]);
    }
}
