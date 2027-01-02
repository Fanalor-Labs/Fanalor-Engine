//! The surface materials whose textures the engine refuses: five or more of
//! their own, which 0.6 took up to eight of. A migration cannot put them in
//! layers, since their shader reads them by name, so it names them
//! (docs/guide/13-3d.md, *Textures with layers*).

use std::collections::BTreeMap;
use std::path::Path;

use fanalor_assets::browse::EntryKind;
use fanalor_assets::{compose_custom, MaterialDomain, MaterialFile};

/// What is wrong with the textures of `text`, a `.material.ron`, in the words
/// its load has for it. `None` for one with nothing wrong in them, a sprite's,
/// and one that does not read, which its load says.
fn refused(text: &str) -> Option<String> {
    let file: MaterialFile = ron::from_str(text).ok()?;
    if file.domain != MaterialDomain::Surface || file.shader.is_empty() {
        return None;
    }
    // Composed around no shader: what it says is of the textures alone.
    compose_custom("", &BTreeMap::new(), &file.textures, file.lighting).err()
}

/// A problem line, `path: why`, for every such material under `folder`, in path
/// order.
pub fn refused_in(folder: &Path) -> Result<Vec<String>, String> {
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
        if let Some(why) = refused(&text) {
            found.push(format!("{}: {why}", path.display()));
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
        let found = refused_in(&root).expect("read");
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("five.material.ron: "), "{found:?}");
        assert!(found[0].contains("Layers(Color, [\"0.png\","), "{found:?}");
    }
}
