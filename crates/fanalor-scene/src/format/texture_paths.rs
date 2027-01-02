//! Which image files a scene file's records name, read without a world.
//!
//! What a loader needs to decode a scene's textures on a worker before the
//! entities naming them arrive: the decode is most of a texture's cost, and
//! the entity's own resolve then finds the texture already in the store.
//! The same components the loop resolves textures for (`spawning.rs`
//! in `fanalor-core`, and a `Sprite3D`'s and a 3D emitter's on the frame); one this list misses is still drawn — its texture is
//! decoded where it is resolved, on the frame, as before.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use fanalor_assets::{AssetPath, MaterialDomain};
use fanalor_render::texture::TextureUse;

use super::save::EntityRecord;
use crate::{
    MeshInstance3D, ParticleEmitter2D, ParticleEmitter3D, PointLight2D, Sprite2D, Sprite3D, Tilemap,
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
/// block's texture paths listed, colour and data alike. A material that
/// will not read, or is a sprite's, names nothing here; the frame says why
/// when it draws the mesh.
pub fn surface_texture_paths<'a>(
    records: impl IntoIterator<Item = &'a EntityRecord>,
    root: &Path,
) -> Vec<AssetPath> {
    let mut images = ImageUses::default();
    add_surfaces(&mut images, records, root);
    images.list.into_iter().map(|(path, _)| path).collect()
}

/// Every image `records` name — [`texture_paths`] and
/// [`surface_texture_paths`], each once — and what 3D surfaces read it as:
/// the smaller levels it is to be decoded with
/// ([`DecodedTexture::decode_for`](fanalor_assets::DecodedTexture::decode_for)).
/// None for one only 2D draws, or a 3D sprite or emitter cuts frames from.
pub fn image_uses(records: &[EntityRecord], root: &Path) -> Vec<(AssetPath, Vec<TextureUse>)> {
    let mut images = ImageUses::default();
    for path in texture_paths(records) {
        images.add(path, None);
    }
    for record in records {
        let sprite = record.components.get(Sprite3D::NAME);
        let sprite = sprite.and_then(|value| value.into_rust::<Sprite3D>().ok());
        let emitter = record.components.get(ParticleEmitter3D::NAME);
        let emitter = emitter.and_then(|value| value.into_rust::<ParticleEmitter3D>().ok());
        let whole = [
            sprite.as_ref().and_then(Sprite3D::whole_image),
            emitter.as_ref().and_then(ParticleEmitter3D::whole_image),
        ];
        for (path, read_as) in whole.into_iter().flatten() {
            images.add(path.clone(), Some(read_as));
        }
    }
    add_surfaces(&mut images, records, root);
    images.list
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

fn add_surfaces<'a>(
    images: &mut ImageUses,
    records: impl IntoIterator<Item = &'a EntityRecord>,
    root: &Path,
) {
    let mut materials = HashSet::new();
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
        if file.domain != MaterialDomain::Surface {
            continue;
        }
        let Ok(uses) = file.surface_image_uses() else {
            continue;
        };
        for (path, read_as) in uses {
            images.add(path, Some(read_as));
        }
    }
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
        let (puff, smoke) = (spawn(), spawn());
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
        let registry = ComponentRegistry::with_defaults();
        let file = to_scene_file(&world, &registry).expect("saved");

        let mut found = image_uses(&file.entities, &root);
        found.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
        let cut = TextureUse::cut_out(0.5);
        let sprite3d = Sprite3D::new(path("leaf.png"));
        let (_, read_as) = sprite3d.whole_image().expect("its image");
        assert!(found[0].1.contains(&cut) && found[0].1.contains(&read_as));
        assert_eq!(found[0].0, path("leaf.png"));
        assert_eq!(found[1], (path("leaf_n.png"), vec![TextureUse::Normal]));
        let read_as = vec![TextureUse::Translucent];
        assert_eq!(found[2], (path("puff.png"), read_as));
        assert_eq!(found[3], (path("smoke.png"), vec![]), "cut into frames");
        assert_eq!(found[4], (path("walk.png"), vec![]), "cut into frames");
        assert_eq!(found.len(), 5);
    }
}
