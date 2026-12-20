//! What a build will compile, before it starts: from `cargo metadata`, the
//! crates the editor and the game need on this machine (the total the
//! progress counts towards) and the project's local packages — its
//! members and any other path dependency — which
//! [`owners`](super::owners) guards.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

/// A package taken by path: a workspace member, or a folder beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Local {
    /// Its name.
    pub name: String,
    /// Cargo's package id, as its build messages name it.
    pub id: String,
    /// `name@version`: the spec `cargo clean -p` takes. Its full id would
    /// do no better — cargo cleans by name and version whatever the
    /// path, and says it ignored the rest.
    pub spec: String,
}

/// What `cargo metadata` says of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    /// Every package taken by path — no registry, no git — sorted by name:
    /// what another project's build in a shared folder can be mistaken
    /// for.
    pub local: Vec<Local>,
    /// The members the build names with `--package`, sorted: the set the
    /// editor's hot reload builds ([`reload_set`]), so both resolve the
    /// same features and the stamp takes the reloaded game.
    pub packages: Vec<String>,
    /// Whether the launched editor is in `packages` only because the Hub
    /// added it: it takes no `fanalor-editor`, so its hot reload builds
    /// the set without it, which may resolve other features.
    pub editor_apart: bool,
    /// How many crates building `packages` compiles: them and every crate
    /// they need to build and run, not their tests' crates.
    pub total: usize,
}

impl Metadata {
    /// The local packages' names.
    pub fn local_names(&self) -> Vec<String> {
        self.local.iter().map(|l| l.name.clone()).collect()
    }

    /// The `cargo clean -p` spec of the local package `name`.
    pub fn spec(&self, name: &str) -> String {
        self.local
            .iter()
            .find(|l| l.name == name)
            .map_or_else(|| name.to_owned(), |l| l.spec.clone())
    }

    /// The local package with the id `id`, if it is one.
    pub fn local_name(&self, id: &str) -> Option<&str> {
        self.local
            .iter()
            .find(|l| l.id == id)
            .map(|l| l.name.as_str())
    }
}

/// The host triple from `cargo -vV` (its `host: …` line).
pub fn host_triple(version_output: &str) -> Option<String> {
    version_output
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .map(|host| host.trim().to_owned())
}

/// The engine's editor crate: a member depending on it builds an editor.
pub const EDITOR_CRATE: &str = "fanalor-editor";

/// The members the editor's hot reload builds with the game `game`
/// (`fanalor-editor/src/game/source.rs`, `editors`): the game, and every
/// member that is the editor crate or depends on it as a normal
/// dependency — in 184's template, `<game>-editor` and not `<game>-mcp`,
/// whose dependency on it is a dev one. `editor`, the member the Hub
/// launches, is added when it is not among them (a project whose editor
/// does not take the engine's: only the tests' toy one). Sorted.
pub fn reload_set(packages: &[Value], members: &[&str], game: &str, editor: &str) -> Vec<String> {
    let mut set: Vec<String> = packages
        .iter()
        .filter(|p| p["id"].as_str().is_some_and(|id| members.contains(&id)))
        .filter(|p| {
            p["name"].as_str() == Some(game)
                || p["name"].as_str() == Some(EDITOR_CRATE)
                || p["dependencies"].as_array().is_some_and(|dependencies| {
                    dependencies
                        .iter()
                        .any(|d| d["name"].as_str() == Some(EDITOR_CRATE) && d["kind"].is_null())
                })
        })
        .filter_map(|p| p["name"].as_str().map(str::to_owned))
        .collect();
    if !set.iter().any(|name| name == editor) {
        set.push(editor.to_owned());
    }
    set.sort();
    set.dedup();
    set
}

/// [`Metadata`] from `cargo metadata --format-version 1
/// --filter-platform <host>`'s JSON, for a build of the game `game` with
/// the editor `editor` ([`reload_set`]).
pub fn from_json(json: &Value, game: &str, editor: &str) -> Result<Metadata, String> {
    let packages = json["packages"]
        .as_array()
        .ok_or("cargo metadata lists no packages")?;
    let name_of: HashMap<&str, &str> = packages
        .iter()
        .filter_map(|p| Some((p["id"].as_str()?, p["name"].as_str()?)))
        .collect();
    let members: Vec<&str> = json["workspace_members"]
        .as_array()
        .ok_or("cargo metadata lists no workspace members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let nodes: HashMap<&str, &Value> = json["resolve"]["nodes"]
        .as_array()
        .ok_or("cargo metadata has no resolved graph")?
        .iter()
        .filter_map(|node| Some((node["id"].as_str()?, node)))
        .collect();

    for root in [game, editor] {
        if !members.iter().any(|id| name_of.get(id) == Some(&root)) {
            return Err(format!("no member {root} in this workspace"));
        }
    }
    let roots = reload_set(packages, &members, game, editor);
    let editor_apart = !reload_set(packages, &members, game, game)
        .iter()
        .any(|name| name == editor);
    let mut stack: Vec<&str> = Vec::new();
    for root in &roots {
        let id = members
            .iter()
            .find(|id| name_of.get(*id) == Some(&root.as_str()))
            .ok_or_else(|| format!("no member {root} in this workspace"))?;
        stack.push(id);
    }
    let mut seen: HashSet<&str> = HashSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        let Some(node) = nodes.get(id) else {
            continue;
        };
        for dep in node["deps"].as_array().into_iter().flatten() {
            if builds_with(dep) {
                if let Some(pkg) = dep["pkg"].as_str() {
                    stack.push(pkg);
                }
            }
        }
    }
    let mut local: Vec<Local> = packages
        .iter()
        .filter(|p| p["source"].is_null())
        .filter_map(|p| {
            let name = p["name"].as_str()?;
            Some(Local {
                name: name.to_owned(),
                id: p["id"].as_str()?.to_owned(),
                spec: format!("{name}@{}", p["version"].as_str()?),
            })
        })
        .collect();
    local.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    Ok(Metadata {
        local,
        packages: roots,
        editor_apart,
        total: seen.len(),
    })
}

/// Whether a dependency edge is followed by a build: a normal or a build
/// dependency, not one only tests and examples use.
fn builds_with(dep: &Value) -> bool {
    dep["dep_kinds"].as_array().is_some_and(|kinds| {
        kinds
            .iter()
            .any(|kind| kind["kind"].is_null() || kind["kind"].as_str() == Some("build"))
    })
}
