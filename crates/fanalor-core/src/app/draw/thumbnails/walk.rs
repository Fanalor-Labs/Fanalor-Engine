//! The files a thumbnail is drawn from: the asset, and every file it
//! reads, followed to the end — a prefab's nested prefabs, models,
//! textures, atlases and materials, a model's buffers and images, a
//! material's images and shader, a clip's sound.
//!
//! A RON asset (scene, prefab, material, atlas, clip settings) names a
//! file by a string, whatever its component or field: `Path("…")` in a
//! scene, a plain string in a material or an atlas. So every string in
//! it that is an asset path to a file — one there, or one of a kind the
//! engine loads — is followed, rather than a list of fields kept beside
//! the registry that a new component with an asset field would have to
//! join. A glTF model names its buffers and images by URI, listed from
//! its JSON ([`fanalor_assets::read_model_files`]).

use std::collections::HashSet;
use std::path::Path;

use fanalor_assets::browse::EntryKind;
use fanalor_assets::fanalor_gltf::Limits;
use fanalor_assets::{AssetPath, ModelImport};

use super::Kind;
use crate::app::draw::render_settings::DEFAULT_RENDER_SETTINGS;
use crate::app::DEFAULT_SORTING_LAYERS;

/// The most of a RON file read for the strings it holds: far past any
/// scene an editor writes; a larger file's strings are not followed.
const MAX_RON_BYTES: u64 = 64 * 1024 * 1024;

/// `path` and every file it reads, each once, in the order first named:
/// what its thumbnail's key hashes. A file that is missing is listed all
/// the same, so its arrival changes the key.
pub(super) fn walk(root: &Path, path: &AssetPath) -> Vec<AssetPath> {
    let mut seen = HashSet::from([path.clone()]);
    let mut files = vec![path.clone()];
    let mut next = 0;
    while let Some(file) = files.get(next).cloned() {
        next += 1;
        for named in named_by(root, &file) {
            if seen.insert(named.clone()) {
                files.push(named);
            }
        }
    }
    files
}

/// What a thumbnail of `kind` is drawn from: `path`'s walk, and for one
/// drawn through a side world the project's render settings and sorting
/// layers, which its picture's look and its sprites' order follow.
pub(super) fn files_of(root: &Path, path: &AssetPath, kind: Kind) -> Vec<AssetPath> {
    let mut files = walk(root, path);
    if matches!(kind, Kind::World | Kind::Material) {
        for settings in [DEFAULT_RENDER_SETTINGS, DEFAULT_SORTING_LAYERS] {
            let settings = AssetPath::new(settings).expect("the settings' names are asset paths");
            if !files.contains(&settings) {
                files.push(settings);
            }
        }
    }
    files
}

/// The files `file` names directly.
fn named_by(root: &Path, file: &AssetPath) -> Vec<AssetPath> {
    let name = file.as_str();
    if fanalor_assets::watch::is_model(name) {
        let mut files =
            fanalor_assets::read_model_files(root, file, &Limits::DEFAULT).unwrap_or_default();
        files.push(ModelImport::path_for(file));
        return files;
    }
    if !name.ends_with(".ron") {
        return Vec::new();
    }
    let full = root.join(name);
    let readable = std::fs::metadata(&full).is_ok_and(|m| m.len() <= MAX_RON_BYTES);
    let Some(text) = readable
        .then(|| std::fs::read_to_string(&full).ok())
        .flatten()
    else {
        return Vec::new();
    };
    strings(&text)
        .into_iter()
        .filter_map(|s| asset_file(root, &s))
        .collect()
}

/// The file `s` names, if it names one: an asset path — a model's part
/// (`models/crate.glb#Mesh0/Primitive0`) cut to its file — whose last
/// component has an extension, and which is a regular file there or, not
/// there, of a kind the engine loads.
fn asset_file(root: &Path, s: &str) -> Option<AssetPath> {
    let file = s.split_once('#').map_or(s, |(file, _)| file);
    let name = file.rsplit('/').next()?;
    let (stem, extension) = name.rsplit_once('.')?;
    if stem.is_empty()
        || extension.is_empty()
        || !extension.chars().all(|c| c.is_ascii_alphanumeric())
    {
        return None;
    }
    let path = AssetPath::new(file).ok()?;
    match std::fs::metadata(root.join(path.as_str())) {
        Ok(meta) => meta.is_file().then_some(path),
        Err(_) => (EntryKind::of_file(path.as_str()) != EntryKind::Other).then_some(path),
    }
}

/// Every string literal in RON `text`, unescaped: `"…"` and raw
/// `r#"…"#`, outside comments and character literals.
fn strings(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut last = ' ';
                for c in chars.by_ref() {
                    if last == '*' && c == '/' {
                        break;
                    }
                    last = c;
                }
            }
            '\'' => {
                // A character literal: `'"'` is no string's start.
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => {
                            chars.next();
                        }
                        '\'' => break,
                        _ => {}
                    }
                }
            }
            '"' => {
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some('r') => s.push('\r'),
                            Some('0') => s.push('\0'),
                            // `\u{…}` and `\x…` name no path an asset can
                            // have; kept as written, so it names nothing.
                            Some(other) => s.push(other),
                            None => break,
                        },
                        c => s.push(c),
                    }
                }
                out.push(s);
            }
            'r' if matches!(chars.peek(), Some('"' | '#')) => {
                let mut hashes = 0;
                while chars.peek() == Some(&'#') {
                    chars.next();
                    hashes += 1;
                }
                if chars.next() != Some('"') {
                    continue;
                }
                let mut s = String::new();
                'raw: while let Some(c) = chars.next() {
                    if c == '"' {
                        let mut closing = 0;
                        while closing < hashes && chars.peek() == Some(&'#') {
                            chars.next();
                            closing += 1;
                        }
                        if closing == hashes {
                            break 'raw;
                        }
                        s.push('"');
                        s.extend(std::iter::repeat_n('#', closing));
                        continue;
                    }
                    s.push(c);
                }
                out.push(s);
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_string_outside_comments_and_characters_is_read() {
        let text = r##"(
            // "commented.png"
            /* "blocked.png" */
            a: '"', b: "one \"quoted\".png", c: r#"raw "two".png"#, d: Path("x/y.ron"),
        )"##;
        assert_eq!(
            strings(text),
            ["one \"quoted\".png", "raw \"two\".png", "x/y.ron"]
        );
    }

    #[test]
    fn a_name_is_a_file_only_with_an_extension_and_a_loadable_kind_or_there() {
        let root = fanalor_testkit::scratch_root();
        std::fs::write(root.join("notes.txt"), "x").expect("written");
        let at = |s: &str| asset_file(&root, s).map(|p| p.as_str().to_owned());
        assert_eq!(
            at("models/crate.glb#Mesh0/Primitive0").as_deref(),
            Some("models/crate.glb")
        );
        assert_eq!(
            at("missing.png").as_deref(),
            Some("missing.png"),
            "a loadable kind"
        );
        assert_eq!(at("notes.txt").as_deref(), Some("notes.txt"), "there");
        assert_eq!(at("missing.txt"), None, "neither");
        assert_eq!(at("Hello world."), None, "no extension");
        assert_eq!(at("Player"), None);
        assert_eq!(at("../outside.png"), None, "not an asset path");

        std::fs::create_dir_all(root.join("folder.png")).expect("a folder");
        assert_eq!(at("folder.png"), None, "there, but no regular file");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/dev/zero", root.join("zero.png")).expect("linked");
            assert_eq!(at("zero.png"), None, "a link to a device");
        }
    }

    #[test]
    fn a_ground_is_read_with_every_layer_of_its_textures() {
        let root = fanalor_testkit::scratch_root();
        std::fs::write(
            root.join("ground.material.ron"),
            r#"(version: 1, domain: Surface, shader: "ground.wgsl", textures: {
                "albedo": Layers(Color, ["grass.png", "", "rock.png"]),
                "weights": Layers(Data, ["weights.png"]),
            })"#,
        )
        .expect("written");
        let material = AssetPath::new("ground.material.ron").expect("valid");
        let files = walk(&root, &material);
        let names: Vec<&str> = files.iter().map(AssetPath::as_str).collect();
        let named = ["ground.wgsl", "grass.png", "rock.png", "weights.png"];
        // A shader is a file that is there or nothing.
        assert_eq!(names[1..], named[1..]);
    }

    #[test]
    fn a_model_is_read_with_its_import_settings_there_or_not() {
        let root = fanalor_testkit::scratch_root();
        let mut builder = fanalor_testkit::gltf::GltfBuilder::new();
        builder.add_quad(None);
        std::fs::write(root.join("crate.gltf"), builder.to_gltf()).expect("written");
        let model = AssetPath::new("crate.gltf").expect("valid");
        let names = |root: &Path| -> Vec<String> {
            walk(root, &model)
                .iter()
                .map(|p| p.as_str().to_owned())
                .collect()
        };
        assert_eq!(names(&root), ["crate.gltf", "crate.gltf.import.ron"]);
        std::fs::write(
            root.join("crate.gltf.import.ron"),
            r#"(materials: {"Wood": "oak.material.ron"})"#,
        )
        .expect("written");
        assert_eq!(
            names(&root),
            ["crate.gltf", "crate.gltf.import.ron", "oak.material.ron"],
            "its remapped material followed"
        );
    }
}
