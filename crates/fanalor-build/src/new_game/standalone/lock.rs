//! A standalone game's `Cargo.lock`, seeded from the engine's: a new game
//! starts on the versions the engine was tested with, and an upgrade moves
//! to the next release's ([`reseed_lock`]) instead of to the newest each
//! crate allows.

use std::collections::HashSet;
use std::path::Path;

use toml_edit::{DocumentMut, Item, Value};

use super::Engine;

/// The engine's lockfile, as this library was built: the lock of
/// [`Engine::release`]. Cargo drops what a game does not use and resolves
/// the engine's own crates from their tag or path on the first build.
pub(in crate::new_game) const ENGINE_LOCK: &str = include_str!("../../../../../Cargo.lock");

/// The engine's lockfile for `engine`: this release's, built in, for its
/// tag; a checkout's own `Cargo.lock` for a path; `None` for another tag,
/// whose lock this library does not carry.
pub(super) fn of(engine: &Engine) -> Result<Option<String>, String> {
    match engine {
        Engine::Git { tag, .. } => {
            Ok((*tag == super::release_tag()).then(|| ENGINE_LOCK.to_owned()))
        }
        Engine::Path(root) => {
            let path = root.join("Cargo.lock");
            std::fs::read_to_string(&path)
                .map(Some)
                .map_err(|e| format!("cannot read the engine's {}: {e}", path.display()))
        }
    }
}

/// Merges `engine`'s `Cargo.lock` into the standalone game's at `dir`, as
/// [`super::create`] seeds a new one: every package the engine's lock
/// names is taken as the engine's — its versions, the `fanalor-*` crates
/// left for cargo to resolve from the root manifest's pin — and every
/// other the game's lock has (the game's own crates, a dependency it
/// added) is kept as it is. A project manager calls it after moving the
/// pin to a new release; moving the pin alone re-locks only the engine's
/// crates, and `cargo update` would move every crate past what the
/// release was tested with.
///
/// Refuses, changing nothing, a root `Cargo.toml` whose `fanalor-*`
/// dependencies do not all name `engine` (move the pin first), and a
/// tag whose lock this library does not carry — it carries
/// [`Engine::release`]'s; a path's is read from the checkout.
pub fn reseed_lock(dir: &Path, engine: &Engine) -> Result<(), String> {
    pinned(dir, engine)?;
    let engine_lock = of(engine)?.ok_or_else(|| {
        format!(
            "this build of fanalor-build carries the engine's {} Cargo.lock, not that of {}",
            super::release_tag(),
            describe(engine)
        )
    })?;
    reseed_lock_from(dir, engine, &engine_lock)
}

/// [`reseed_lock`] from `engine_lock`, the engine's `Cargo.lock` at
/// `engine` read elsewhere — a project manager fetches the lock of a tag
/// this library does not carry from the engine's repository. Refuses,
/// changing nothing, a root `Cargo.toml` whose `fanalor-*` dependencies
/// do not all name `engine`.
pub fn reseed_lock_from(dir: &Path, engine: &Engine, engine_lock: &str) -> Result<(), String> {
    pinned(dir, engine)?;
    let engine_lock = engine_lock.to_owned();
    let lock_path = dir.join("Cargo.lock");
    let merged = match std::fs::read_to_string(&lock_path) {
        Ok(game) => merge(&engine_lock, &game)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => engine_lock,
        Err(e) => return Err(format!("cannot read {}: {e}", lock_path.display())),
    };
    std::fs::write(&lock_path, merged)
        .map_err(|e| format!("cannot write {}: {e}", lock_path.display()))
}

/// Refuses unless the root `Cargo.toml` in `dir` takes every `fanalor-*`
/// crate from `engine`.
fn pinned(dir: &Path, engine: &Engine) -> Result<(), String> {
    let manifest_path = dir.join("Cargo.toml");
    let manifest = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("cannot read {}: {e}", manifest_path.display()))?;
    pinned_to(&manifest, engine)
}

/// `engine` in words, for an error.
fn describe(engine: &Engine) -> String {
    match engine {
        Engine::Git { url, tag } => format!("{url} at {tag}"),
        Engine::Path(root) => root.display().to_string(),
    }
}

/// Whether every `fanalor-*` dependency of the workspace `manifest` names
/// `engine`: its git URL and tag, or a crate under its path.
fn pinned_to(manifest: &str, engine: &Engine) -> Result<(), String> {
    let document: DocumentMut = manifest
        .parse()
        .map_err(|e| format!("the root Cargo.toml is not TOML: {e}"))?;
    let dependencies = document
        .get("workspace")
        .and_then(|w| w.get("dependencies"))
        .and_then(Item::as_table_like)
        .ok_or("the root Cargo.toml has no [workspace.dependencies]")?;
    let mut engine_crates = 0;
    for (name, item) in dependencies.iter() {
        if !name.starts_with("fanalor-") {
            continue;
        }
        engine_crates += 1;
        let field = |key: &str| {
            item.as_table_like()
                .and_then(|t| t.get(key))
                .and_then(Item::as_value)
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        let agrees = match engine {
            Engine::Git { url, tag } => {
                field("git").as_deref() == Some(url) && field("tag").as_deref() == Some(tag)
            }
            Engine::Path(root) => field("path").is_some_and(|path| {
                path == super::folder::toml_path(&root.join("crates").join(name))
            }),
        };
        if !agrees {
            return Err(format!(
                "the root Cargo.toml takes `{name}` from elsewhere than {}: move every `fanalor-*` pin to it first",
                describe(engine)
            ));
        }
    }
    if engine_crates == 0 {
        return Err("the root Cargo.toml takes no `fanalor-*` crate".into());
    }
    Ok(())
}

/// `engine`'s lock with every package of `game`'s whose name `engine`'s
/// does not have.
fn merge(engine: &str, game: &str) -> Result<String, String> {
    let mut merged: DocumentMut = engine
        .parse()
        .map_err(|e| format!("the engine's Cargo.lock is not TOML: {e}"))?;
    let game: DocumentMut = game
        .parse()
        .map_err(|e| format!("the game's Cargo.lock is not TOML: {e}"))?;
    let packages = merged
        .get_mut("package")
        .and_then(Item::as_array_of_tables_mut)
        .ok_or("the engine's Cargo.lock lists no packages")?;
    let engine_names: HashSet<String> = packages
        .iter()
        .filter_map(|p| p.get("name").and_then(Item::as_str).map(str::to_owned))
        .collect();
    let kept = game
        .get("package")
        .and_then(Item::as_array_of_tables)
        .into_iter()
        .flat_map(|tables| tables.iter())
        .filter(|p| {
            p.get("name")
                .and_then(Item::as_str)
                .is_some_and(|name| !engine_names.contains(name))
        });
    for package in kept {
        packages.push(package.clone());
    }
    Ok(merged.to_string())
}

#[cfg(test)]
mod tests;
