//! A custom surface's own textures: a picture each, or several in layers.

use fanalor_assets::{AssetPath, CustomTextureFile};
use fanalor_core::egui::{self, RichText, Ui};
use fanalor_render::render3d::{TextureSpace, CUSTOM_TEXTURES};

use super::super::super::path_field::{self, PathEdit};
use super::add_row;
use crate::surface_doc::SurfaceDoc;

/// What the path fields hint at.
const HINT: &str = "textures/x.png";

/// A row per texture — its path or its layers', colour or data, remove — and a
/// row to add one, up to the four a surface may sample.
pub(super) fn show(ui: &mut Ui, doc: &mut SurfaceDoc) {
    ui.label(RichText::new("textures").weak()).on_hover_text(
        "read in the shader by name: textureSample(<name>, surface_sampler, uv), or \
         textureSample(<name>, surface_sampler, uv, layer) for one with layers, \
         <name>_layers how many; colour is decoded from sRGB, data read as stored",
    );
    let mut removed = None;
    egui::Grid::new("surface_textures")
        .num_columns(3)
        .show(ui, |ui| {
            for (name, texture) in doc.textures_mut().iter_mut() {
                ui.push_id(name.as_str(), |ui| {
                    ui.label(name);
                    texture_row(ui, texture);
                    if ui.small_button("×").on_hover_text("remove").clicked() {
                        removed = Some(name.clone());
                    }
                });
                ui.end_row();
            }
        });
    if let Some(name) = removed {
        doc.textures_mut().remove(&name);
    }
    let taken: Vec<String> = doc.textures_mut().keys().cloned().collect();
    let room = taken.len() < CUSTOM_TEXTURES;
    // What is read as what, and whether in layers.
    const KINDS: [(&str, (TextureSpace, bool)); 4] = [
        ("Color", (TextureSpace::Color, false)),
        ("Data", (TextureSpace::Data, false)),
        ("Color layers", (TextureSpace::Color, true)),
        ("Data layers", (TextureSpace::Data, true)),
    ];
    let added = add_row(ui, "surface_add_texture", &taken, &KINDS, room);
    if let Some((name, (space, layered))) = added {
        let texture = if layered {
            CustomTextureFile::Layers(space, Vec::new())
        } else {
            CustomTextureFile::picture(space)
        };
        doc.textures_mut().insert(name, texture);
    }
    if !room {
        ui.label(
            RichText::new(format!(
                "{CUSTOM_TEXTURES} textures: a surface's most, each of which may hold layers"
            ))
            .weak()
            .small(),
        );
    }
}

/// One texture's path, or one a layer, and how they are read.
fn texture_row(ui: &mut Ui, texture: &mut CustomTextureFile) {
    ui.vertical(|ui| {
        if let Some(paths) = texture.layers_mut() {
            layers(ui, paths);
        }
        ui.horizontal(|ui| {
            if let CustomTextureFile::Color(path) | CustomTextureFile::Data(path) = texture {
                edit(ui, path);
            }
            let mut space = texture.space();
            egui::ComboBox::from_id_salt("space")
                .selected_text(format!("{space:?}"))
                .width(60.0)
                .show_ui(ui, |ui| {
                    for value in [TextureSpace::Color, TextureSpace::Data] {
                        ui.selectable_value(&mut space, value, format!("{value:?}"));
                    }
                });
            if space != texture.space() {
                texture.set_space(space);
            }
        });
    });
}

/// A field for `path`, written when it is committed.
fn edit(ui: &mut Ui, path: &mut String) {
    let committed = path.clone();
    match path_field::show(ui, "texture", HINT, &committed) {
        Some(PathEdit::Set(to)) => *path = to.as_str().to_owned(),
        Some(PathEdit::Cleared) => path.clear(),
        None => {}
    }
}

/// What is done to a list of layers from one of its rows, or under them.
#[derive(Debug, Clone, PartialEq)]
enum Change {
    /// Layer `n` goes before the one above it.
    Up(usize),
    Remove(usize),
    Add(AssetPath),
}

impl Change {
    fn apply(self, paths: &mut Vec<String>) {
        match self {
            Self::Up(at) if at > 0 && at < paths.len() => paths.swap(at - 1, at),
            Self::Remove(at) if at < paths.len() => drop(paths.remove(at)),
            Self::Add(path) => paths.push(path.as_str().to_owned()),
            Self::Up(_) | Self::Remove(_) => {}
        }
    }
}

/// A row per layer, with the number the shader reads it by, and a field whose
/// path is added as the next: typed, or dropped from the browser.
fn layers(ui: &mut Ui, paths: &mut Vec<String>) {
    let mut change = None;
    for (at, path) in paths.iter_mut().enumerate() {
        ui.push_id(at, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(at.to_string()).weak())
                    .on_hover_text("the layer's number in the shader");
                edit(ui, path);
                let up = ui.add_enabled(at > 0, egui::Button::new("⏶").small());
                if up.on_hover_text("before the one above").clicked() {
                    change = Some(Change::Up(at));
                }
                if ui.small_button("×").on_hover_text("remove").clicked() {
                    change = Some(Change::Remove(at));
                }
            });
        });
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new("add").weak())
            .on_hover_text("the next layer; the first says how large they all are");
        if let Some(PathEdit::Set(path)) = path_field::show(ui, "add_layer", HINT, "") {
            path_field::clear(ui, "add_layer");
            change = Some(Change::Add(path));
        }
    });
    if let Some(change) = change {
        change.apply(paths);
    }
}

#[cfg(test)]
mod tests {
    use fanalor_core::egui::epaint::Shape;
    use fanalor_testkit::scratch_root;

    use super::*;

    /// Every text the inspector draws for `doc`.
    fn texts(doc: &mut SurfaceDoc) -> Vec<String> {
        fn walk(shape: &Shape, out: &mut Vec<String>) {
            match shape {
                Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
                Shape::Text(text) => out.push(text.galley.text().to_owned()),
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 1200.0));
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        // Twice: a grid sizes itself on its first frame.
        let _ = ctx.run_ui(input.clone(), |ui| super::super::show(ui, doc));
        let output = ctx.run_ui(input, |ui| super::super::show(ui, doc));
        let mut out = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    }

    #[test]
    fn a_surface_takes_up_to_four_textures_and_says_when_it_is_full() {
        let root = scratch_root();
        let path = AssetPath::new("materials/ground.material.ron").expect("a path");
        let mut doc = SurfaceDoc::create(&root, &path).expect("created");
        *doc.shader_mut() = "materials/ground.wgsl".to_owned();
        for i in 0..4 {
            let full = texts(&mut doc)
                .iter()
                .any(|t| t.contains("a surface's most"));
            assert!(!full, "room for one more past {i}");
            let texture = CustomTextureFile::Data(format!("textures/{i}.png"));
            doc.textures_mut().insert(format!("layer{i}"), texture);
        }
        let texts = texts(&mut doc);
        assert!(
            texts
                .iter()
                .any(|t| t.starts_with("4 textures: a surface's most")),
            "{texts:?}"
        );
        for i in 0..4 {
            assert!(texts.iter().any(|t| *t == format!("layer{i}")), "{i}");
        }
    }

    #[test]
    fn a_texture_with_layers_shows_a_field_a_layer_numbered_as_the_shader_reads_them() {
        let root = scratch_root();
        let path = AssetPath::new("materials/ground.material.ron").expect("a path");
        let mut doc = SurfaceDoc::create(&root, &path).expect("created");
        *doc.shader_mut() = "materials/ground.wgsl".to_owned();
        let paths = ["textures/grass.png", "textures/rock.png"].map(str::to_owned);
        let layers = CustomTextureFile::Layers(TextureSpace::Color, paths.to_vec());
        doc.textures_mut().insert("albedo".to_owned(), layers);
        let texts = texts(&mut doc);
        for shown in [
            "albedo",
            "0",
            "textures/grass.png",
            "1",
            "textures/rock.png",
            "add",
        ] {
            assert!(texts.iter().any(|t| t == shown), "{shown}: {texts:?}");
        }
        let kept = doc.textures_mut()["albedo"].paths().to_vec();
        assert_eq!(kept, paths, "showing it changes nothing");
    }

    #[test]
    fn layers_are_added_moved_and_removed() {
        let mut paths = Vec::new();
        for name in ["a.png", "b.png", "c.png"] {
            Change::Add(AssetPath::new(name).expect("a path")).apply(&mut paths);
        }
        Change::Up(2).apply(&mut paths);
        assert_eq!(paths, ["a.png", "c.png", "b.png"]);
        Change::Up(0).apply(&mut paths);
        Change::Remove(1).apply(&mut paths);
        assert_eq!(paths, ["a.png", "b.png"]);
        Change::Remove(2).apply(&mut paths);
        assert_eq!(paths.len(), 2, "no such layer");
    }
}
