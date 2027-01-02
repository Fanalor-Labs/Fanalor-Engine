//! A custom surface's own textures, as the file names them and as they
//! resolve: a picture each, or several in layers.

use std::collections::BTreeMap;

use fanalor_render::render3d::{CustomSlot, StandardSurface, TextureSpace, CUSTOM_TEXTURES};
use fanalor_render::texture::TextureUse;
use serde::{Deserialize, Serialize};

use crate::path::AssetPath;

/// One of a custom surface's textures in the file, by how its bytes are
/// read — `"noise": Data("textures/noise.png")`, `"decal":
/// Color("textures/decal.png")` — or several pictures in one, each a layer:
/// `"ground": Layers(Color, ["textures/grass.png", "textures/rock.png"])`.
///
/// The shader reads layers as a `texture_2d_array`
/// ([`compose_surface`](fanalor_render::render3d::compose_surface)). They are
/// one size, the first one's: the others are resized to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CustomTextureFile {
    /// A picture, decoded from sRGB.
    Color(String),
    /// Numbers, read as stored.
    Data(String),
    /// Pictures, from layer 0, all read as one or the other. An empty path
    /// is a white layer; an empty list a texture of none.
    Layers(TextureSpace, Vec<String>),
}

impl CustomTextureFile {
    /// One picture, none yet.
    pub fn picture(space: TextureSpace) -> Self {
        match space {
            TextureSpace::Color => Self::Color(String::new()),
            TextureSpace::Data => Self::Data(String::new()),
        }
    }

    /// Every path as written: one, or one a layer.
    pub fn paths(&self) -> &[String] {
        match self {
            Self::Color(path) | Self::Data(path) => std::slice::from_ref(path),
            Self::Layers(_, paths) => paths,
        }
    }

    /// The paths, to edit.
    pub fn paths_mut(&mut self) -> &mut [String] {
        match self {
            Self::Color(path) | Self::Data(path) => std::slice::from_mut(path),
            Self::Layers(_, paths) => paths,
        }
    }

    /// Its layers, to add to or take from; `None` for one picture.
    pub fn layers_mut(&mut self) -> Option<&mut Vec<String>> {
        match self {
            Self::Color(_) | Self::Data(_) => None,
            Self::Layers(_, paths) => Some(paths),
        }
    }

    /// How it is read.
    pub fn space(&self) -> TextureSpace {
        match self {
            Self::Color(_) => TextureSpace::Color,
            Self::Data(_) => TextureSpace::Data,
            Self::Layers(space, _) => *space,
        }
    }

    /// Reads the same paths as `space`.
    pub fn set_space(&mut self, space: TextureSpace) {
        match self {
            Self::Color(path) | Self::Data(path) => {
                let path = std::mem::take(path);
                *self = match space {
                    TextureSpace::Color => Self::Color(path),
                    TextureSpace::Data => Self::Data(path),
                };
            }
            Self::Layers(read_as, _) => *read_as = space,
        }
    }

    /// What the shader declares for it, called `name`.
    pub(super) fn slot<'a>(&self, name: &'a str) -> CustomSlot<'a> {
        match self {
            Self::Color(_) | Self::Data(_) => CustomSlot::picture(name),
            Self::Layers(_, paths) => {
                CustomSlot::layers(name, u32::try_from(paths.len()).unwrap_or(u32::MAX))
            }
        }
    }
}

/// A custom texture resolved: its WGSL name, its image or images and how they
/// are read.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomTexturePath {
    /// What the shader calls it.
    pub name: String,
    /// What it holds.
    pub images: CustomImages,
    /// Colour or data.
    pub space: TextureSpace,
}

/// The images of a custom texture, each from the asset root; `None` for one
/// named with no image yet (white, as a standard slot left empty).
#[derive(Debug, Clone, PartialEq)]
pub enum CustomImages {
    /// One picture.
    Picture(Option<AssetPath>),
    /// One a layer, from layer 0.
    Layers(Vec<Option<AssetPath>>),
}

impl CustomImages {
    /// Every image named, in order.
    pub fn iter(&self) -> impl Iterator<Item = &AssetPath> {
        let images = match self {
            Self::Picture(image) => std::slice::from_ref(image),
            Self::Layers(images) => images,
        };
        images.iter().flatten()
    }

    /// Its one picture, where it is that and is named.
    pub fn picture(&self) -> Option<&AssetPath> {
        match self {
            Self::Picture(image) => image.as_ref(),
            Self::Layers(_) => None,
        }
    }

    /// Its layers, where it has them.
    pub fn layers(&self) -> Option<&[Option<AssetPath>]> {
        match self {
            Self::Picture(_) => None,
            Self::Layers(images) => Some(images),
        }
    }
}

impl CustomTexturePath {
    /// Its layers and what `surface` reads them as, where it has layers and
    /// one of them names an image.
    pub(super) fn layer_use(
        &self,
        surface: &StandardSurface,
    ) -> Option<(&[Option<AssetPath>], TextureUse)> {
        let layers = self.images.layers()?;
        let named = layers.iter().any(Option::is_some);
        named.then(|| (layers, surface.custom_use(self.space)))
    }
}

/// The textures `textures` names, checked as asset paths, in name order —
/// the order the shader binds them. One with no path yet is a slot with no
/// image: it reads white, and the shading still compiles.
pub fn custom_texture_paths(
    textures: &BTreeMap<String, CustomTextureFile>,
) -> Result<Vec<CustomTexturePath>, String> {
    let resolve = |name: &str, raw: &String| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        let path = AssetPath::new(trimmed);
        path.map(Some)
            .map_err(|e| format!("texture {name:?} {raw:?}: {e}"))
    };
    textures
        .iter()
        .map(|(name, file)| {
            let images = match file {
                CustomTextureFile::Color(raw) | CustomTextureFile::Data(raw) => {
                    CustomImages::Picture(resolve(name, raw)?)
                }
                CustomTextureFile::Layers(_, raw) => {
                    let layers = raw.iter().map(|raw| resolve(name, raw));
                    CustomImages::Layers(layers.collect::<Result<_, _>>()?)
                }
            };
            Ok(CustomTexturePath {
                name: name.clone(),
                images,
                space: file.space(),
            })
        })
        .collect()
}

/// What to write in the place of `textures`, more than a surface has: those
/// that are pictures read as one thing in the layers of one, and where that is
/// not enough those read as the other too. For a material of 0.6, which had
/// room for eight.
pub(super) fn in_layers(textures: &BTreeMap<String, CustomTextureFile>) -> String {
    const GUIDE: &str = "docs/guide/13-3d.md, \"Textures with layers\", has it before and after";
    let pictures = |space: TextureSpace| {
        let of_space = move |(name, file): (&String, &CustomTextureFile)| match file {
            CustomTextureFile::Layers(..) => None,
            _ if file.space() != space => None,
            _ => Some((name.clone(), file.paths().concat())),
        };
        (space, textures.iter().filter_map(of_space).collect())
    };
    let mut groups: Vec<(TextureSpace, Vec<(String, String)>)> =
        vec![pictures(TextureSpace::Color), pictures(TextureSpace::Data)];
    groups.retain(|(_, pictures)| pictures.len() > 1);
    groups.sort_by_key(|(_, pictures)| std::cmp::Reverse(pictures.len()));
    let mut left = textures.len();
    let mut say = Vec::new();
    for (space, pictures) in &groups {
        if left <= CUSTOM_TEXTURES {
            break;
        }
        left -= pictures.len() - 1;
        let names: Vec<&str> = pictures.iter().map(|(name, _)| name.as_str()).collect();
        let paths: Vec<&str> = pictures.iter().map(|(_, path)| path.as_str()).collect();
        say.push(format!(
            "instead of {} write one of them, \"{}\": Layers({space:?}, {paths:?})",
            names.join(", "),
            names[0]
        ));
    }
    let Some((_, pictures)) = groups.first() else {
        return format!("Write several as the layers of one: {GUIDE}");
    };
    format!(
        "To have {left}, {}; and read each in the shader by its number: textureSample({}, \
         surface_sampler, uv, 1) for \"{}\". {GUIDE}",
        say.join(", and "),
        pictures[0].0,
        pictures[1].0
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layers(space: TextureSpace, paths: &[&str]) -> CustomTextureFile {
        CustomTextureFile::Layers(space, paths.iter().map(|p| (*p).to_owned()).collect())
    }

    #[test]
    fn layers_are_written_as_a_list_and_read_back() {
        let file = layers(TextureSpace::Color, &["t/grass.png", "", "t/rock.png"]);
        let text = ron::to_string(&file).expect("written");
        assert_eq!(text, r#"Layers(Color,["t/grass.png","","t/rock.png"])"#);
        assert_eq!(ron::from_str::<CustomTextureFile>(&text), Ok(file.clone()));
        assert_eq!(file.slot("ground"), CustomSlot::layers("ground", 3));
        assert_eq!(file.paths().len(), 3);
        let of: BTreeMap<_, _> = [("ground".to_owned(), file)].into();
        let resolved = custom_texture_paths(&of).expect("paths");
        let named: Vec<&str> = resolved[0].images.iter().map(AssetPath::as_str).collect();
        assert_eq!(named, ["t/grass.png", "t/rock.png"]);
        let images = resolved[0].images.layers().expect("layers");
        assert_eq!(images[1], None, "a white layer keeps its place");
        assert!(resolved[0].images.picture().is_none());
    }

    #[test]
    fn a_path_out_of_the_root_is_refused_by_the_texture_it_is_in() {
        let of = [(
            "ground".to_owned(),
            layers(TextureSpace::Data, &["a.png", "../b.png"]),
        )];
        let error = custom_texture_paths(&of.into()).expect_err("outside");
        assert!(
            error.contains("ground") && error.contains("../b.png"),
            "{error}"
        );
    }

    #[test]
    fn a_list_with_no_image_asks_for_nothing() {
        let of: BTreeMap<_, _> = [
            ("none".to_owned(), layers(TextureSpace::Data, &[])),
            ("white".to_owned(), layers(TextureSpace::Data, &["", ""])),
        ]
        .into();
        for texture in custom_texture_paths(&of).expect("paths") {
            assert!(texture.layer_use(&StandardSurface::DEFAULT).is_none());
        }
    }

    #[test]
    fn the_space_of_either_kind_can_be_changed() {
        let mut picture = CustomTextureFile::Color("a.png".to_owned());
        picture.set_space(TextureSpace::Data);
        assert_eq!(picture, CustomTextureFile::Data("a.png".to_owned()));
        let mut several = layers(TextureSpace::Data, &["a.png"]);
        several.set_space(TextureSpace::Color);
        assert_eq!(several, layers(TextureSpace::Color, &["a.png"]));
    }
}
