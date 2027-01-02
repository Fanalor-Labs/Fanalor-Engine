//! The standalone workspace's root `Cargo.toml`: the engine's crates from
//! its tag or its path, the third-party crates its members name at the
//! versions and features the engine's own root manifest gives them, and
//! the engine's `dev` and `dist` profiles — a dependency's profiles do not
//! apply to the workspace that builds it.
//!
//! Read from the engine's root manifest as this library was built: one
//! list of versions, the engine's, not a second one typed here.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use toml_edit::{DocumentMut, InlineTable, Item, Table, Value};

use super::Engine;
use crate::new_game::taken::manifest::dependencies;

/// The engine's root manifest, as this library was built from it.
const ENGINE_MANIFEST: &str = include_str!("../../../../../Cargo.toml");

/// The root manifest's template.
pub(super) const TEMPLATE: &str = include_str!("../../../template/standalone/Cargo.toml.tpl");

/// The profiles a game's workspace needs from the engine's.
const PROFILES: [&str; 2] = ["dev", "dist"];

/// The root manifest, its names still to fill in, and the engine's
/// edition it gives every member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Root {
    /// The manifest's text.
    pub text: String,
    /// The engine's edition.
    pub edition: String,
}

/// The root manifest of a workspace whose members' manifests are
/// `members`, taking the engine from `engine`.
pub(super) fn root(members: &[&str], engine: &Engine) -> Result<Root, String> {
    root_from(ENGINE_MANIFEST, members, engine)
}

/// [`root`] against the engine manifest `engine_manifest`'s text.
fn root_from(engine_manifest: &str, members: &[&str], engine: &Engine) -> Result<Root, String> {
    let document: DocumentMut = engine_manifest
        .trim_start_matches('\u{feff}')
        .parse()
        .map_err(|e| format!("the engine's Cargo.toml: {e}"))?;
    let workspace = |key: &str| document.get("workspace").and_then(|w| w.get(key));
    let edition = workspace("package")
        .and_then(|package| package.get("edition"))
        .and_then(Item::as_str)
        .ok_or("the engine's Cargo.toml gives no edition")?
        .to_owned();
    let shared = workspace("dependencies")
        .and_then(Item::as_table_like)
        .ok_or("the engine's Cargo.toml has no [workspace.dependencies]")?;

    let mut names = BTreeSet::new();
    for member in members {
        names.extend(dependencies(member)?);
    }
    let (ours, theirs): (Vec<_>, Vec<_>) = names
        .into_iter()
        .partition(|name| name.starts_with("fanalor-"));

    let mut engine_lines = String::new();
    for name in &ours {
        let line = format!("{name} = {}", engine_crate(engine, name)?);
        let _ = writeln!(engine_lines, "{line}");
    }
    let mut third_party = String::new();
    for name in &theirs {
        let value = shared
            .get(name)
            .and_then(Item::as_value)
            .ok_or_else(|| {
                format!("the template depends on `{name}`, which the engine's [workspace.dependencies] does not give")
            })?;
        let _ = writeln!(third_party, "{name} = {}", bare(value));
    }
    let profile = document
        .get("profile")
        .and_then(Item::as_table)
        .ok_or("the engine's Cargo.toml has no profiles")?;
    let mut profiles = String::new();
    for name in PROFILES {
        let table = profile
            .get(name)
            .and_then(Item::as_table)
            .ok_or_else(|| format!("the engine's Cargo.toml has no [profile.{name}]"))?;
        emit(&format!("profile.{name}"), table, &mut profiles);
    }
    let text = TEMPLATE
        .replace("{{engine_dependencies}}", engine_lines.trim_end())
        .replace("{{dependencies}}", third_party.trim_end())
        .replace("{{profiles}}", profiles.trim_end())
        .replace("{{edition}}", &edition);
    Ok(Root { text, edition })
}

/// The engine crate `name`, as `engine` gives it.
fn engine_crate(engine: &Engine, name: &str) -> Result<String, String> {
    let mut table = InlineTable::new();
    match engine {
        Engine::Git { url, tag } => {
            table.insert("git", Value::from(url.as_str()));
            table.insert("tag", Value::from(tag.as_str()));
        }
        Engine::Path(root) => {
            let dir = root.join("crates").join(name);
            if !dir.join("Cargo.toml").is_file() {
                return Err(format!(
                    "{} is not the engine's: it has no crate {name} ({} is not there)",
                    root.display(),
                    dir.join("Cargo.toml").display()
                ));
            }
            let path = super::folder::toml_path(&dir);
            table.insert("path", Value::from(path));
        }
    }
    Ok(bare(&Value::InlineTable(table)))
}

/// `value` as TOML, without the spaces and comments around it.
fn bare(value: &Value) -> String {
    let mut value = value.clone();
    value.decor_mut().clear();
    if let Value::InlineTable(table) = &mut value {
        table.fmt();
    }
    value.to_string()
}

/// `table`'s keys under `[path]`, then each table in it under its own
/// header — without the engine's comments, which name its own files.
/// A table only dotted keys name (`package` of `[profile.dev.package."*"]`)
/// gets no header of its own, as cargo's own file has none.
fn emit(path: &str, table: &Table, out: &mut String) {
    let values: Vec<_> = table
        .iter()
        .filter_map(|(key, item)| item.as_value().map(|value| (key, value)))
        .collect();
    if !values.is_empty() || !table.is_implicit() {
        if !out.is_empty() {
            out.push('\n');
        }
        let _ = writeln!(out, "[{path}]");
        for (key, value) in values {
            let _ = writeln!(out, "{} = {}", key_text(key), bare(value));
        }
    }
    for (key, item) in table.iter() {
        if let Item::Table(inner) = item {
            emit(&format!("{path}.{}", key_text(key)), inner, out);
        }
    }
}

/// A key as TOML writes it: bare when it can be, quoted when not (`"*"`).
fn key_text(key: &str) -> String {
    let bare = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if bare {
        key.to_owned()
    } else {
        format!("{:?}", key)
    }
}

#[cfg(test)]
mod tests;
