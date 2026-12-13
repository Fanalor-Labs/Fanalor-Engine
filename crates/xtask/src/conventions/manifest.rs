//! What the rules read from a member's `Cargo.toml`: its package name, its
//! targets' paths, and each dependency entry with the version it writes,
//! if it writes one.

use toml_edit::{DocumentMut, Item, TableLike};

/// The tables cargo reads dependencies from, the old `_` spellings
/// included; each also under `[target.<cfg>.…]`.
const TABLES: [&str; 5] = [
    "dependencies",
    "dev-dependencies",
    "build-dependencies",
    "dev_dependencies",
    "build_dependencies",
];

/// A member's manifest, as far as the rules go.
#[derive(Debug, Default)]
pub struct Manifest {
    /// `[package] name`.
    pub package: String,
    /// `[lib] path`, when it moves the library from `src/lib.rs`.
    pub lib_path: Option<String>,
    /// Each `[[bin]] path`.
    pub bin_paths: Vec<String>,
    /// Every dependency that writes a version: its table and key.
    pub pinned: Vec<Pinned>,
}

/// A dependency entry that writes its own version.
#[derive(Debug, PartialEq)]
pub struct Pinned {
    /// The table it is in: `dependencies`, `target.'cfg(unix)'.dev-dependencies`.
    pub table: String,
    /// Its key.
    pub name: String,
}

impl Manifest {
    /// Parses `text`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let document: DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
        let root = document.as_table();
        let package = root
            .get("package")
            .and_then(|package| package.get("name"))
            .and_then(Item::as_str)
            .ok_or("no `[package] name`")?
            .to_owned();
        let lib_path = root
            .get("lib")
            .and_then(|lib| lib.get("path"))
            .and_then(Item::as_str)
            .map(str::to_owned);
        let bin_paths = root
            .get("bin")
            .and_then(Item::as_array_of_tables)
            .map(|bins| {
                bins.iter()
                    .filter_map(|bin| bin.get("path").and_then(Item::as_str))
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let mut pinned = Vec::new();
        collect(root, "", &mut pinned);
        if let Some(targets) = root.get("target").and_then(Item::as_table_like) {
            for (target, tables) in targets.iter() {
                if let Some(tables) = tables.as_table_like() {
                    collect(tables, &format!("target.'{target}'."), &mut pinned);
                }
            }
        }
        Ok(Self {
            package,
            lib_path,
            bin_paths,
            pinned,
        })
    }
}

fn collect(table: &dyn TableLike, prefix: &str, pinned: &mut Vec<Pinned>) {
    for kind in TABLES {
        let Some(dependencies) = table.get(kind).and_then(Item::as_table_like) else {
            continue;
        };
        for (name, item) in dependencies.iter() {
            // `log = "0.4"` writes a version as plainly as `{ version = … }`.
            let versioned = item.is_str()
                || item
                    .as_table_like()
                    .is_some_and(|entry| entry.contains_key("version"));
            if versioned {
                pinned.push(Pinned {
                    table: format!("{prefix}{kind}"),
                    name: name.to_owned(),
                });
            }
        }
    }
}

/// The 1-based line of `text` that declares dependency `name`: `name =`,
/// `name.workspace`, or a `[….name]` table. 1 when none does, so the
/// manifest is still named.
pub fn line_of(text: &str, name: &str) -> usize {
    text.lines()
        .position(|line| {
            let line = line.trim_start();
            let declares = line
                .strip_prefix(name)
                .is_some_and(|rest| rest.trim_start().starts_with(['=', '.']));
            declares || line.ends_with(&format!(".{name}]"))
        })
        .map_or(1, |index| index + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"
[package]
name = "demo"

[lib]
path = "src/demo.rs"

[[bin]]
name = "demo"
path = "src/main.rs"

[dependencies]
log.workspace = true
serde = { workspace = true, features = ["derive"] }
glam = "0.30"
local = { path = "../local" }

[dev-dependencies.rand]
version = "0.9"

[target.'cfg(unix)'.build-dependencies]
cc = { version = "1", optional = true }
"#;

    #[test]
    fn a_version_written_in_a_member_is_found_in_every_table() {
        let manifest = Manifest::parse(MANIFEST).expect("parses");
        assert_eq!(manifest.package, "demo");
        assert_eq!(manifest.lib_path.as_deref(), Some("src/demo.rs"));
        assert_eq!(manifest.bin_paths, ["src/main.rs"]);
        let pinned: Vec<(&str, &str)> = manifest
            .pinned
            .iter()
            .map(|p| (p.table.as_str(), p.name.as_str()))
            .collect();
        assert_eq!(
            pinned,
            [
                ("dependencies", "glam"),
                ("dev-dependencies", "rand"),
                ("target.'cfg(unix)'.build-dependencies", "cc"),
            ]
        );
        assert_eq!(line_of(MANIFEST, "glam"), 15);
        assert_eq!(line_of(MANIFEST, "rand"), 18);
        assert_eq!(line_of(MANIFEST, "nowhere"), 1);
    }

    #[test]
    fn a_manifest_without_a_package_name_is_an_error() {
        assert!(Manifest::parse("[workspace]\n").is_err());
        assert!(Manifest::parse("[package\n").is_err());
    }
}
