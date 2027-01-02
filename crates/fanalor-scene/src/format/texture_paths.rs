//! Which image files a scene file's records name, read without a world.
//!
//! What a loader needs to decode a scene's textures on a worker before the
//! entities naming them arrive: the decode is most of a texture's cost, and
//! the entity's own resolve then finds the texture already in the store.
//! The same components the loop resolves textures for (`spawning.rs`
//! in `fanalor-core`, and a `Sprite3D`'s, a 3D emitter's and a decal's on
//! the frame); one this list misses is still drawn — its texture is
//! decoded where it is resolved, on the frame, as before.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use fanalor_assets::{AssetPath, MaterialDomain, MaterialFile, TextureLayers};
use fanalor_render::texture::TextureUse;

use super::save::EntityRecord;
use crate::{
    Decal3D, MeshInstance3D, ParticleEmitter2D, ParticleEmitter3D, PointLight2D, Sprite2D,
    Sprite3D, Tilemap,
};

/// Every texture `records` name, each once, in the order first named.
/// A component that will not read names nothing here; spawning it is what
/// reports the error.
pub fn texture_paths<'a>(records: impl IntoIterator<Item = &'a EntityRecord>) -> Vec<AssetPath> {
    let mut seen = HashSet::new();
    let mut paths = Vec::new();
    let mut add = |path: Option<AssetPath>| {
        if let Some(path) = path {
            if seen.insert(path.clone()) {
                paths.push(path);
            }
        }
    };
    for record in records {
        for (name, value) in &record.components {
            match name.as_str() {
                Sprite2D::NAME => {
                    if let Ok(sprite) = value.into_rust::<Sprite2D>() {
                        add(sprite.texture);
                        add(sprite.normal_map);
                    }
                }
                Sprite3D::NAME => {
                    if let Ok(sprite) = value.into_rust::<Sprite3D>() {
                        add(sprite.texture);
                    }
                }
                Tilemap::NAME => {
                    if let Ok(map) = value.into_rust::<Tilemap>() {
                        add(map.texture);
                        add(map.normal_map);
                    }
                }
                ParticleEmitter2D::NAME => {
                    if let Ok(emitter) = value.into_rust::<ParticleEmitter2D>() {
                        add(emitter.texture);
                    }
                }
                ParticleEmitter3D::NAME => {
                    if let Ok(emitter) = value.into_rust::<ParticleEmitter3D>() {
                        add(emitter.texture);
                    }
                }
                Decal3D::NAME => {
                    if let Ok(decal) = value.into_rust::<Decal3D>() {
                        add(decal.whole_image().map(|(path, _)| path.clone()));
                    }
                }
                PointLight2D::NAME => {
                    if let Ok(light) = value.into_rust::<PointLight2D>() {
                        add(light.cookie);
                    }
                }
                _ => {}
            }
        }
    }
    paths
}

/// Every image the surface materials of `records`' meshes name, each
/// once: each material file read from `root` (once), its `standard`
/// block's texture paths listed and its own after, each layer of one among
/// them, colour and data alike. A material that will not read, or is a
/// sprite's, names nothing here; the frame says why when it draws the mesh.
pub fn surface_texture_paths<'a>(
    records: impl IntoIterator<Item = &'a EntityRecord>,
    root: &Path,
) -> Vec<AssetPath> {
    let mut images = ImageUses::default();
    for file in surface_files(records, root) {
        let paths = file.surface_texture_paths();
        for path in paths.iter().flat_map(|paths| paths.iter()) {
            images.add(path.clone(), None);
        }
    }
    images.list.into_iter().map(|(path, _)| path).collect()
}

/// What a scene's textures are loaded from: [`image_uses`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NamedImages {
    /// Every image that is a texture of its own, each once, and what 3D
    /// surfaces read it as: the smaller levels it is to be decoded with
    /// ([`DecodedTexture::decode_for`](fanalor_assets::DecodedTexture::decode_for)).
    /// None for one only 2D draws, or a 3D sprite or emitter cuts
    /// frames from.
    pub pictures: Vec<(AssetPath, Vec<TextureUse>)>,
    /// Every texture whose layers are images, each once
    /// ([`Textures::load_ahead`](fanalor_assets::Textures::load_ahead)).
    pub layers: Vec<TextureLayers>,
}

/// Every image `records` name: [`texture_paths`] and the surface materials'.
pub fn image_uses(records: &[EntityRecord], root: &Path) -> NamedImages {
    let mut images = ImageUses::default();
    for path in texture_paths(records) {
        images.add(path, None);
    }
    for record in records {
        let sprite = record.components.get(Sprite3D::NAME);
        let sprite = sprite.and_then(|value| value.into_rust::<Sprite3D>().ok());
        let emitter = record.components.get(ParticleEmitter3D::NAME);
        let emitter = emitter.and_then(|value| value.into_rust::<ParticleEmitter3D>().ok());
        let decal = record.components.get(Decal3D::NAME);
        let decal = decal.and_then(|value| value.into_rust::<Decal3D>().ok());
        let whole = [
            sprite.as_ref().and_then(Sprite3D::whole_image),
            emitter.as_ref().and_then(ParticleEmitter3D::whole_image),
            decal.as_ref().and_then(Decal3D::whole_image),
        ];
        for (path, read_as) in whole.into_iter().flatten() {
            images.add(path.clone(), Some(read_as));
        }
    }
    let mut layers = Vec::new();
    for file in surface_files(records, root) {
        for (path, read_as) in file.surface_image_uses().unwrap_or_default() {
            images.add(path, Some(read_as));
        }
        for of in file.surface_layer_uses().unwrap_or_default() {
            if !layers.contains(&of) {
                layers.push(of);
            }
        }
    }
    NamedImages {
        pictures: images.list,
        layers,
    }
}

/// Images in the order first named, each with every use named.
#[derive(Default)]
struct ImageUses {
    list: Vec<(AssetPath, Vec<TextureUse>)>,
    at: HashMap<AssetPath, usize>,
}

impl ImageUses {
    fn add(&mut self, path: AssetPath, read_as: Option<TextureUse>) {
        let list = &mut self.list;
        let at = *self.at.entry(path).or_insert_with_key(|path| {
            list.push((path.clone(), Vec::new()));
            list.len() - 1
        });
        let uses = &mut list[at].1;
        if let Some(read_as) = read_as.filter(|read_as| !uses.contains(read_as)) {
            uses.push(read_as);
        }
    }
}

/// The surface material files `records`' meshes name, each once: one that
/// will not read is left out.
fn surface_files<'a>(
    records: impl IntoIterator<Item = &'a EntityRecord>,
    root: &Path,
) -> Vec<MaterialFile> {
    let mut materials = HashSet::new();
    let mut files = Vec::new();
    for record in records {
        let Some(value) = record.components.get(MeshInstance3D::NAME) else {
            continue;
        };
        let Some(material) = value
            .into_rust::<MeshInstance3D>()
            .ok()
            .and_then(|mesh| mesh.material)
        else {
            continue;
        };
        if !materials.insert(material.clone()) {
            continue;
        }
        let Ok(file) = fanalor_assets::read_material_file(root, &material) else {
            continue;
        };
        if file.domain == MaterialDomain::Surface {
            files.push(file);
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{to_scene_file, ComponentRegistry};
    use crate::{Name, SceneId};
    use fanalor_ecs::World;

    fn path(raw: &str) -> AssetPath {
        AssetPath::new(raw).expect("valid")
    }

    #[test]
    fn every_texture_named_is_listed_once() {
        let mut world = World::new();
        for texture in ["a.png", "b.png", "a.png"] {
            let entity = world.spawn();
            world.insert(entity, SceneId::new());
            let sprite = Sprite2D {
                texture: Some(path(texture)),
                ..Sprite2D::default()
            };
            world.insert(entity, sprite);
        }
        let plain = world.spawn();
        world.insert(plain, SceneId::new());
        world.insert(plain, Name::new("no texture"));
        let file = to_scene_file(&world, &ComponentRegistry::with_defaults()).expect("saves");

        let mut found = texture_paths(&file.entities);
        found.sort_by(|a, b| a.as_str().cmp(b.as_str()));

        assert_eq!(found, vec![path("a.png"), path("b.png")]);
    }

    #[test]
    fn a_mesh_s_surface_material_names_its_images_once() {
        let root = fanalor_testkit::scratch_root();
        std::fs::create_dir_all(root.join("m")).expect("a folder");
        std::fs::write(
            root.join("m/brick.material.ron"),
            r#"(version: 1, domain: Surface, standard: (
                base_color_texture: "t/brick.png", normal_texture: "t/brick_n.png"))"#,
        )
        .expect("written");
        let mut world = World::new();
        for _ in 0..2 {
            let entity = world.spawn();
            world.insert(entity, SceneId::new());
            world.insert(
                entity,
                MeshInstance3D::new(fanalor_assets::BuiltinMesh::Cube)
                    .with_material(path("m/brick.material.ron")),
            );
        }
        let missing = world.spawn();
        world.insert(missing, SceneId::new());
        world.insert(
            missing,
            MeshInstance3D::new(fanalor_assets::BuiltinMesh::Cube)
                .with_material(path("m/none.material.ron")),
        );
        let registry = ComponentRegistry::with_defaults();
        let file = to_scene_file(&world, &registry).expect("saved");
        assert_eq!(
            surface_texture_paths(&file.entities, &root),
            [path("t/brick.png"), path("t/brick_n.png")]
        );
    }

    #[test]
    fn an_image_carries_what_each_surface_naming_it_reads_it_as() {
        let root = fanalor_testkit::scratch_root();
        std::fs::write(
            root.join("leaf.material.ron"),
            r#"(version: 1, domain: Surface, standard: (
                base_color_texture: "leaf.png", alpha: Mask(0.5),
                normal_texture: "leaf_n.png"))"#,
        )
        .expect("written");
        let mut world = World::new();
        let mut spawn = || {
            let entity = world.spawn();
            world.insert(entity, SceneId::new());
            entity
        };
        let (mesh, flat, whole, framed) = (spawn(), spawn(), spawn(), spawn());
        let (puff, smoke, print) = (spawn(), spawn(), spawn());
        let cube = MeshInstance3D::new(fanalor_assets::BuiltinMesh::Cube);
        world.insert(mesh, cube.with_material(path("leaf.material.ron")));
        let sprite = Sprite2D {
            texture: Some(path("leaf.png")),
            ..Sprite2D::default()
        };
        world.insert(flat, sprite);
        world.insert(whole, Sprite3D::new(path("leaf.png")));
        let sheet = Sprite3D {
            atlas: Some(path("walk.atlas.ron")),
            ..Sprite3D::new(path("walk.png"))
        };
        world.insert(framed, sheet);
        let puffs = ParticleEmitter3D {
            texture: Some(path("puff.png")),
            ..ParticleEmitter3D::default()
        };
        let frames = ParticleEmitter3D {
            texture: Some(path("smoke.png")),
            flipbook: Some(crate::particles::Flipbook::new(path("smoke.atlas.ron"))),
            ..ParticleEmitter3D::default()
        };
        world.insert(puff, puffs);
        world.insert(smoke, frames);
        let foot = Decal3D::picture(path("foot.png"), fanalor_render::glam::Vec3::ONE);
        world.insert(print, foot);
        let registry = ComponentRegistry::with_defaults();
        let file = to_scene_file(&world, &registry).expect("saved");

        let mut found = image_uses(&file.entities, &root).pictures;
        found.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
        let cut = TextureUse::cut_out(0.5);
        let sprite3d = Sprite3D::new(path("leaf.png"));
        let (_, read_as) = sprite3d.whole_image().expect("its image");
        let translucent = || vec![TextureUse::Translucent];
        assert_eq!(found[0], (path("foot.png"), translucent()));
        assert_eq!(found[1].0, path("leaf.png"));
        assert!(found[1].1.contains(&cut) && found[1].1.contains(&read_as));
        assert_eq!(found[2], (path("leaf_n.png"), vec![TextureUse::Normal]));
        assert_eq!(found[3], (path("puff.png"), translucent()));
        assert_eq!(found[4], (path("smoke.png"), vec![]), "cut into frames");
        assert_eq!(found[5], (path("walk.png"), vec![]), "cut into frames");
        assert_eq!(found.len(), 6);
    }

    #[test]
    fn the_layers_of_a_texture_are_one_to_load_and_each_an_image_named() {
        let root = fanalor_testkit::scratch_root();
        let ground = r#"(version: 1, domain: Surface, shader: "g.wgsl", textures: {
            "albedo": Layers(Color, ["grass.png", "", "rock.png"]),
            "normals": Layers(Data, []),
            "weights": Data("weights.png"),
        })"#;
        let mut world = World::new();
        // Two materials of the same layers: one texture.
        for name in ["a.material.ron", "b.material.ron"] {
            std::fs::write(root.join(name), ground).expect("written");
            let entity = world.spawn();
            world.insert(entity, SceneId::new());
            let cube = MeshInstance3D::new(fanalor_assets::BuiltinMesh::Cube);
            world.insert(entity, cube.with_material(path(name)));
        }
        let registry = ComponentRegistry::with_defaults();
        let file = to_scene_file(&world, &registry).expect("saved");
        let found = image_uses(&file.entities, &root);
        let weights = (path("weights.png"), vec![TextureUse::Data]);
        assert_eq!(found.pictures, [weights]);
        let albedo = TextureLayers {
            images: vec![Some(path("grass.png")), None, Some(path("rock.png"))],
            read_as: TextureUse::Color,
        };
        assert_eq!(found.layers, [albedo]);
        let named = ["grass.png", "rock.png", "weights.png"].map(path);
        assert_eq!(surface_texture_paths(&file.entities, &root), named);
    }
}
