//! The thumbnails drawn on the GPU, each through a side world drawn alone
//! (`app/side_world.rs`): a scene, a prefab or a model spawned as
//! authored; a material on a sphere (a surface's) or a quad (a sprite's),
//! a world of one entity.

use fanalor_assets::{AssetPath, BuiltinMesh, MaterialDomain, MeshPath};
use fanalor_ecs::World;
use fanalor_render::{Filter, RenderTarget};
use fanalor_scene::format::to_scene_file;
use fanalor_scene::{MeshInstance3D, SceneId, Sprite2D, SpriteMaterial, Transform2D, Transform3D};

use super::pixels::unpremultiply;
use super::update::Unpainted;
use super::SIZE;
use crate::app::side_world::SideWorldSource;
use crate::app::App;

impl App {
    /// The scene, prefab or model at `path` drawn alone: framed whole,
    /// transparent around it.
    pub(super) fn draw_world_thumbnail(&mut self, path: &AssetPath) -> Result<Vec<u8>, Unpainted> {
        self.draw_thumbnail_source(&SideWorldSource::Prefab(path.clone()))
    }

    /// The material at `path` on what it draws on: a surface's on a lit
    /// sphere, a sprite's on a quad.
    pub(super) fn draw_material_thumbnail(
        &mut self,
        path: &AssetPath,
    ) -> Result<Vec<u8>, Unpainted> {
        let root = self
            .asset_root
            .clone()
            .unwrap_or_else(fanalor_assets::default_root);
        let file = fanalor_assets::read_material_file(&root, path)
            .map_err(|e| Unpainted::Failed(e.to_string()))?;
        let mut world = World::new();
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        match file.domain {
            MaterialDomain::Surface => {
                world.insert(
                    entity,
                    MeshInstance3D::new(MeshPath::Builtin(BuiltinMesh::Sphere))
                        .with_material(path.clone()),
                );
                world.insert(entity, Transform3D::default());
            }
            MaterialDomain::Sprite => {
                let sprite = Sprite2D {
                    material: Some(SpriteMaterial::new(path.clone())),
                    ..Sprite2D::default()
                };
                world.insert(entity, sprite);
                world.insert(entity, Transform2D::default());
            }
        }
        let scene =
            to_scene_file(&world, &self.registry).map_err(|e| Unpainted::Failed(e.to_string()))?;
        self.draw_thumbnail_source(&SideWorldSource::Loaded(scene))
    }

    /// `source` opened in a side world, drawn alone into a picture
    /// [`SIZE`] a side, read back and dropped.
    fn draw_thumbnail_source(&mut self, source: &SideWorldSource) -> Result<Vec<u8>, Unpainted> {
        // Its parts go into the stores a scene fills, which need the asset
        // root's materials.
        if self.materials.is_none() || !self.gpu_usable() {
            return Err(Unpainted::NotYet);
        }
        let Some(renderer) = self.renderer.as_ref() else {
            return Err(Unpainted::NotYet);
        };
        let output = RenderTarget::new(
            renderer.context().device(),
            "asset-thumbnail",
            renderer.context().format(),
            SIZE,
            SIZE,
            Filter::Linear,
        );
        let id = self
            .open_side_world(source)
            .map_err(|e| Unpainted::Failed(e.to_string()))?;
        let drawn = self.draw_side_world(id, &output);
        // Swept before the next draw, so the next thumbnail naming the
        // same model finds it loaded.
        self.drop_side_world(id);
        if !drawn {
            return Err(Unpainted::Retry("its side world was not drawn".to_owned()));
        }
        let Some(renderer) = self.renderer.as_ref() else {
            return Err(Unpainted::NotYet);
        };
        let mut rgba = fanalor_render::read_rgba8(renderer.context(), output.texture(), SIZE, SIZE)
            .map_err(|e| Unpainted::Retry(format!("its picture was not read back: {e}")))?;
        unpremultiply(&mut rgba);
        Ok(rgba)
    }
}
