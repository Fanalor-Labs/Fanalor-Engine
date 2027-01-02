//! The surface materials the engine refuses: five or more textures of their
//! own, which 0.6 took up to eight of, or a shader of theirs that no longer
//! compiles, as one whose function has a name the engine's took since. A
//! migration cannot write either — the shader reads its textures by name,
//! and is the game's own — so it names them, and a game moving to a new
//! engine is told here rather than by a plain surface in the game
//! (docs/guide/03-first-game.md, *Coming from 0.6*).

use std::path::Path;

use fanalor_assets::browse::EntryKind;
use fanalor_assets::{check_custom, compose_custom, AssetPath, MaterialDomain, MaterialFile};

/// What is wrong with `text`, a `.material.ron` somewhere under `folder`, in
/// the words its load has for it. `None` for one with nothing wrong, a
/// sprite's, and one that does not read, which its load says.
///
/// Its shader is looked for from `folder`, an asset root unless a command line
/// named a folder inside one: not there, the textures alone are looked at.
fn refused(text: &str, folder: &Path) -> Option<String> {
    let file: MaterialFile = ron::from_str(text).ok()?;
    if file.domain != MaterialDomain::Surface || file.shader.is_empty() {
        return None;
    }
    let shader = AssetPath::new(&file.shader).ok()?;
    let wgsl = std::fs::read_to_string(folder.join(shader.as_str())).ok();
    let composed = compose_custom(
        wgsl.as_deref().unwrap_or_default(),
        &file.uniforms,
        &file.textures,
        file.lighting,
    );
    match composed {
        Err(why) => Some(why),
        Ok((source, _)) => wgsl
            .and_then(|_| check_custom(source, file.textures.len()).err())
            .map(|why| format!("{}: {why}", file.shader)),
    }
}

/// A problem line, `path: why`, for every such material under `folder`, in path
/// order, the path from `root` when it is under it.
pub fn refused_in(folder: &Path, root: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    super::ron_files(folder, &mut files);
    files.sort();
    let mut found = Vec::new();
    for path in files {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if EntryKind::of_file(&name) != EntryKind::Material {
            continue;
        }
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if let Some(why) = refused(&text, folder) {
            let shown = path.strip_prefix(root).unwrap_or(&path);
            found.push(format!("{}: {why}", shown.display()));
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_material_of_five_textures_is_named_with_what_to_write_and_others_are_not() {
        let root = fanalor_testkit::scratch_root();
        let write = |name: &str, head: &str, count: usize| {
            let textures: String = (0..count)
                .map(|i| format!("\"t{i}\": Color(\"{i}.png\"), "))
                .collect();
            let text = format!("(version: 1, {head}, textures: {{{textures}}})");
            std::fs::write(root.join(name), text).expect("written");
        };
        let surface = "domain: Surface, shader: \"x.wgsl\"";
        write("five.material.ron", surface, 5);
        write("four.material.ron", surface, 4);
        write("sprite.material.ron", "shader: \"x.wgsl\"", 5);
        std::fs::write(root.join("broken.material.ron"), "(version: 1").expect("written");
        let found = refused_in(&root, &root).expect("read");
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("five.material.ron: "), "{found:?}");
        assert!(found[0].contains("Layers(Color, [\"0.png\","), "{found:?}");
    }

    #[test]
    fn a_shader_with_a_name_the_engine_took_is_named_with_its_line_and_others_are_not() {
        let root = fanalor_testkit::scratch_root();
        std::fs::create_dir(root.join("materials")).expect("made");
        let write = |name: &str, text: &str| {
            std::fs::write(root.join("materials").join(name), text).expect("written");
        };
        let surface = "fn surface(in: SurfaceInput) -> Surface { return standard_surface(in); }\n";
        write("taken.wgsl", &format!("fn lamp3d_shadow() {{}}\n{surface}"));
        write("good.wgsl", surface);
        for shader in ["taken", "good", "missing"] {
            let text =
                format!("(version: 1, domain: Surface, shader: \"materials/{shader}.wgsl\")");
            write(&format!("{shader}.material.ron"), &text);
        }
        let found = refused_in(&root, &root).expect("read");
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0]
                .contains("taken.material.ron: materials/taken.wgsl: wgsl:1:4: `lamp3d_shadow`"),
            "{found:?}"
        );
    }
}
