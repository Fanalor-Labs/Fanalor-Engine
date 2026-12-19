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
    /// How many crates building `roots` compiles: the roots and every
    /// crate they need to build and run, not their tests' crates.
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

/// [`Metadata`] from `cargo metadata --format-version 1
/// --filter-platform <host>`'s JSON, for a build of the members named
/// `roots`.
pub fn from_json(json: &Value, roots: &[&str]) -> Result<Metadata, String> {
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

    let mut stack: Vec<&str> = Vec::new();
    for root in roots {
        let id = members
            .iter()
            .find(|id| name_of.get(*id) == Some(root))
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
