//! Moving a project to another engine version: every `fanalor-*` tag in its
//! root manifest rewritten, and nothing else.

use toml_edit::{DocumentMut, Value};

use super::{read_manifest, EngineError, EngineSource, ENGINE_PREFIX};

/// `manifest` (a project's root `Cargo.toml`) with every `fanalor-*` line of
/// `[workspace.dependencies]` at `tag`: its comments, spacing, order and
/// other dependencies as they were, each tag's own decoration kept.
///
/// Refuses what [`read_manifest`] refuses — the engine must be one tag
/// before it can be another — and a project on a path engine, which has
/// no tag to move: its path is edited by hand.
pub fn retag(manifest: &str, tag: &str) -> Result<String, EngineError> {
    match read_manifest(manifest, std::path::Path::new("."))? {
        EngineSource::Git { .. } => {}
        EngineSource::Path(_) => {
            return Err(EngineError::Unsupported {
                krate: "the engine".to_owned(),
                form: "a path, which has no tag to move".to_owned(),
            })
        }
    }
    let mut document: DocumentMut = manifest
        .parse()
        .map_err(|e: toml_edit::TomlError| EngineError::Malformed(e.message().to_owned()))?;
    let dependencies = document
        .get_mut("workspace")
        .and_then(|workspace| workspace.get_mut("dependencies"))
        .and_then(|item| item.as_table_like_mut())
        .ok_or(EngineError::NoEngine)?;
    for (name, item) in dependencies.iter_mut() {
        if !name.get().starts_with(ENGINE_PREFIX) {
            continue;
        }
        let Some(old) = item
            .as_table_like_mut()
            .and_then(|entry| entry.get_mut("tag"))
            .and_then(|tag| tag.as_value_mut())
        else {
            continue;
        };
        let decor = old.decor().clone();
        *old = quoted_as(old, tag);
        *old.decor_mut() = decor;
    }
    Ok(document.to_string())
}

/// `tag` as a string written the way `old` was: a literal `'…'` stays
/// literal when `tag` can be one (no `'`, no line break), else `"…"`.
fn quoted_as(old: &Value, tag: &str) -> Value {
    let literal = match old {
        Value::String(string) => string
            .as_repr()
            .and_then(|repr| repr.as_raw().as_str())
            .is_some_and(|raw| raw.starts_with('\'')),
        _ => false,
    };
    if literal && !tag.contains(['\'', '\n', '\r']) {
        if let Ok(value) = format!("'{tag}'").parse::<Value>() {
            return value;
        }
    }
    Value::from(tag)
}
