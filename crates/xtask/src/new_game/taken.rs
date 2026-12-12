//! The names a new game cannot take: those the workspace already uses.
//!
//! A game is a package of this workspace (`games/*` is a member glob), so
//! its name is the package's, its library's (`my_game`) and its binary's
//! (`my-game`). Cargo refuses every command in a workspace where two
//! packages share a name; two binaries of one name are written to one
//! file, one over the other; and a game named after a dependency its
//! binary also links (`log`) has two crates of one name there and does
//! not build (E0464), nor can `cargo -p log` tell the two packages apart.
//! So a name is refused if a member package, library or binary uses it
//! (read from `cargo metadata`), or a dependency the template's
//! `Cargo.toml` gives every game (`log`, `serde`, the engine's crates).
//!
//! Names are compared as cargo and Rust fold them: a library's name is its
//! package's with `-` as `_`, and a package `my_game` would be a library
//! `my_game` as `my-game`'s is, so `-` and `_` are one character here.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

/// What uses each name the workspace and the template take, by the name
/// folded ([`fold`]).
#[derive(Debug, Clone, Default)]
pub struct Taken {
    by: BTreeMap<String, Vec<String>>,
}

/// What `cargo metadata --no-deps` says, as far as names go.
#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    workspace_root: String,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: String,
    targets: Vec<Target>,
}

#[derive(Deserialize)]
struct Target {
    name: String,
    kind: Vec<String>,
}

/// The target kinds whose name a game's library or binary would share an
/// output with. Tests, benches, examples and build scripts are built apart
/// per package.
const LIBRARY_KINDS: [&str; 6] = ["lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"];

impl Taken {
    /// What the template takes alone: the dependencies its `Cargo.toml`
    /// gives every game, in either dimension.
    pub(super) fn template() -> Self {
        let mut taken = Self::default();
        for dimension in [super::Dimension::D2, super::Dimension::D3] {
            for (path, text) in dimension.files() {
                if path == "Cargo.toml" {
                    for dependency in dependencies(text) {
                        taken.add(
                            dependency,
                            format!("the template's dependency `{dependency}`"),
                        );
                    }
                }
            }
        }
        taken
    }

    /// What the template takes, and every package, library and binary of
    /// the workspace at `workspace`, as `cargo metadata` lists them. Fails
    /// if cargo cannot list them — the workspace's manifest is broken, or
    /// cargo is not there — rather than make a game it cannot check.
    pub fn read(workspace: &Path) -> Result<Self, String> {
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let output = std::process::Command::new(cargo)
            .args(["metadata", "--format-version", "1", "--no-deps"])
            .current_dir(workspace)
            .output()
            .map_err(|e| format!("cannot run `cargo metadata`: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "`cargo metadata` failed in {}, so the names the workspace uses are unknown:\n{}",
                workspace.display(),
                String::from_utf8_lossy(&output.stderr).trim_end()
            ));
        }
        let json = String::from_utf8(output.stdout)
            .map_err(|e| format!("`cargo metadata` wrote something not UTF-8: {e}"))?;
        Self::template().with_metadata(&json)
    }

    /// These names, and those of the packages and their libraries and
    /// binaries in `json`, `cargo metadata --format-version 1`'s output.
    pub(super) fn with_metadata(mut self, json: &str) -> Result<Self, String> {
        let metadata: Metadata = serde_json::from_str(json)
            .map_err(|e| format!("cannot read `cargo metadata`'s output: {e}"))?;
        for package in &metadata.packages {
            let at = Path::new(&package.manifest_path)
                .strip_prefix(&metadata.workspace_root)
                .unwrap_or(Path::new(&package.manifest_path))
                .display()
                .to_string();
            let name = &package.name;
            self.add(name, format!("the package `{name}` ({at})"));
            for target in &package.targets {
                let kind = if target.kind.iter().any(|k| k == "bin") {
                    "binary"
                } else if target
                    .kind
                    .iter()
                    .any(|k| LIBRARY_KINDS.contains(&k.as_str()))
                {
                    "library"
                } else {
                    continue;
                };
                let target = &target.name;
                self.add(target, format!("the {kind} `{target}` of `{name}` ({at})"));
            }
        }
        Ok(self)
    }

    fn add(&mut self, name: &str, what: String) {
        let users = self.by.entry(fold(name)).or_default();
        if !users.contains(&what) {
            users.push(what);
        }
    }

    /// Refuses `package` if anything here uses its name, saying what does.
    pub(super) fn refuses(&self, package: &str) -> Result<(), String> {
        match self.by.get(&fold(package)) {
            None => Ok(()),
            Some(users) => Err(format!(
                "`{package}` is taken by {}; a game of that name would break the workspace's build or overwrite what it builds, so choose another",
                listed(users)
            )),
        }
    }
}

/// `a`, `a and b`, `a, b and c`.
fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// `name` as cargo and Rust compare it: lowercase, `-` as `_`.
fn fold(name: &str) -> String {
    name.to_ascii_lowercase().replace('-', "_")
}

/// The dependencies a `Cargo.toml`'s text names, in every dependency
/// table: `[dependencies]`, `[dev-dependencies]`, `[build-dependencies]`,
/// their `[target.….dependencies]` forms, and a table of one dependency
/// (`[dependencies.log]`). A key's dotted tail (`log.workspace`) is not
/// part of its name.
pub(super) fn dependencies(text: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut in_table = false;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(header) = line.strip_prefix('[') {
            let header = header.trim_start_matches('[').trim_end_matches(']').trim();
            in_table = header.ends_with("dependencies");
            // `[dependencies.log]`: the table is the one dependency.
            if let Some((table, name)) = header.rsplit_once('.') {
                if table.ends_with("dependencies") {
                    names.push(unquoted(name));
                }
            }
            continue;
        }
        if !in_table {
            continue;
        }
        if let Some((key, _)) = line.split_once('=') {
            let name = key.split('.').next().unwrap_or(key);
            names.push(unquoted(name));
        }
    }
    names.retain(|name| !name.is_empty() && !name.contains("{{"));
    names
}

fn unquoted(name: &str) -> &str {
    name.trim().trim_matches('"').trim_matches('\'')
}
