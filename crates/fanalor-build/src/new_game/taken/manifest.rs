//! Package names read out of cargo's TOML: a manifest's dependencies and a
//! lockfile's packages.

use toml_edit::{DocumentMut, Item, TableLike};

/// The tables cargo reads dependencies from, the old `_` spellings
/// included.
const TABLES: [&str; 5] = [
    "dependencies",
    "dev-dependencies",
    "build-dependencies",
    "dev_dependencies",
    "build_dependencies",
];

/// The names a manifest's dependencies take: each one's key — the name its
/// code uses — and, for one renamed (`key = { package = "real" }`), the
/// package's too. From every table cargo reads them from, however it is
/// written (`[dependencies]`, `[dependencies.log]`, an inline table), and
/// from each `[target.<cfg or triple>.*]` form of them.
pub(in crate::new_game) fn dependencies(manifest: &str) -> Result<Vec<String>, String> {
    let document: DocumentMut = manifest.parse().map_err(|e| format!("{e}"))?;
    let root = document.as_table();
    let mut names = Vec::new();
    collect(root, &mut names);
    if let Some(targets) = root.get("target").and_then(Item::as_table_like) {
        for (_, target) in targets.iter() {
            if let Some(target) = target.as_table_like() {
                collect(target, &mut names);
            }
        }
    }
    Ok(names)
}

fn collect(table: &dyn TableLike, names: &mut Vec<String>) {
    for kind in TABLES {
        let Some(dependencies) = table.get(kind).and_then(Item::as_table_like) else {
            continue;
        };
        for (key, item) in dependencies.iter() {
            names.push(key.to_owned());
            let renamed = item
                .as_table_like()
                .and_then(|dependency| dependency.get("package"))
                .and_then(Item::as_str);
            if let Some(package) = renamed {
                names.push(package.to_owned());
            }
        }
    }
}

/// Every package a `Cargo.lock` pins, by its `[[package]]` name, in its
/// order; a name pinned at two versions twice.
pub(in crate::new_game) fn locked_packages(lock: &str) -> Result<Vec<String>, String> {
    Ok(locked(lock)?.into_iter().map(|(name, _)| name).collect())
}

/// The packages of the engine's `Cargo.lock` a game depending on the
/// engine has too: every one from a registry or a repository, and the
/// engine's own crates (`fanalor-*`) — not its sample games and tools,
/// which a lockfile lists like any path package, without a source.
pub(in crate::new_game) fn locked_engine_dependencies(lock: &str) -> Result<Vec<String>, String> {
    Ok(locked(lock)?
        .into_iter()
        .filter(|(name, sourced)| *sourced || name.starts_with("fanalor-"))
        .map(|(name, _)| name)
        .collect())
}

/// Each `[[package]]`'s name, and whether it names a source.
fn locked(lock: &str) -> Result<Vec<(String, bool)>, String> {
    let document: DocumentMut = lock.parse().map_err(|e| format!("{e}"))?;
    let Some(packages) = document.get("package") else {
        return Ok(Vec::new());
    };
    let packages = packages
        .as_array_of_tables()
        .ok_or("`package` is not an array of tables")?;
    packages
        .iter()
        .map(|package| {
            let name = package
                .get("name")
                .and_then(Item::as_str)
                .map(str::to_owned)
                .ok_or_else(|| "a `[[package]]` with no name".to_owned())?;
            Ok((name, package.get("source").is_some()))
        })
        .collect()
}
