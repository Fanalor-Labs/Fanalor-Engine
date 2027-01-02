//! The materials the engine refuses: a surface's with five or more textures of
//! its own, which 0.6 took up to eight of, one whose shader no longer compiles
//! (a function with a name the engine's took since) or is not there, one of a
//! later version. A migration cannot write any of them — the shader reads its
//! textures by name, and is the game's own — so it names them, and a game
//! moving to a new engine is told here rather than by a plain surface in the
//! game (docs/guide/03-first-game.md, *Coming from 0.6*).
//!
//! What is refused is what [`Materials`] says of it on loading it, so this
//! passes no material that a game then warns of. A load stops at the first
//! problem, so each is named with one at a time.

use std::path::{Path, PathBuf};

use fanalor_assets::browse::EntryKind;
use fanalor_assets::{AssetPath, Materials};

/// A problem line, `path: why`, for every such material under `folder`, in path
/// order, the path from `shown_from` when it is under it. `asset_root` is where
/// their shaders' paths are from: `folder`, or a folder it is in.
pub fn refused_in(folder: &Path, asset_root: &Path, shown_from: &Path) -> Vec<String> {
    let mut files = Vec::new();
    super::ron_files(folder, &mut files);
    files.sort();
    let mut materials = Materials::new(asset_root);
    let mut found = Vec::new();
    for path in files {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if EntryKind::of_file(&name) != EntryKind::Material {
            continue;
        }
        if let Some(why) = refused(&mut materials, &path, asset_root) {
            let shown = path.strip_prefix(shown_from).unwrap_or(&path);
            found.push(format!("{}: {}", shown.display(), one_line(&why)));
        }
    }
    found
}

/// Why the load refuses the material at `path`, its shader's name before what
/// is wrong in it.
fn refused(materials: &mut Materials, path: &Path, asset_root: &Path) -> Option<String> {
    let inside = path.strip_prefix(asset_root).unwrap_or(path);
    let asset = match AssetPath::new(&inside.to_string_lossy()) {
        Ok(asset) => asset,
        Err(e) => return Some(e.to_string()),
    };
    let handle = materials.load(&asset);
    let material = materials.get(handle)?;
    let why = material.error.clone()?;
    match &material.shader {
        Some(shader) if why.contains("wgsl:") => Some(format!("{}: {why}", shader.as_str())),
        _ => Some(why),
    }
}

/// `folder` and the asset root its materials' paths are from: the one of `roots`
/// it is inside, both then in full, or `folder` itself when it is one, or is in
/// none of them.
pub fn with_root(folder: &Path, roots: &[PathBuf]) -> (PathBuf, PathBuf) {
    let full = folder.canonicalize().unwrap_or_else(|_| folder.to_owned());
    match roots
        .iter()
        .find(|root| full != **root && full.starts_with(root))
    {
        Some(root) => (full, root.clone()),
        None => (folder.to_owned(), folder.to_owned()),
    }
}

/// `why` as one line, for a reader that takes lines: a shader error is several,
/// what is wrong, the place, a drawing of the source and notes. All but the
/// drawing is kept.
fn one_line(why: &str) -> String {
    let kept: Vec<String> = why
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.contains('│'))
        .map(|line| match line.strip_prefix("┌─ ") {
            Some(place) => format!("at {place}"),
            None => line.strip_prefix("= ").unwrap_or(line).to_owned(),
        })
        .collect();
    kept.join("; ")
}

#[cfg(test)]
mod tests;
