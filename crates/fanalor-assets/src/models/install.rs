//! Putting a prepared model's parts into the stores, under the handles a
//! previous load of the same file gave them.

use std::collections::HashSet;

use super::images::upload;
use super::prepare::Prepared;
use super::{ModelAsset, ModelMaterial, ModelMesh, ModelPrimitive, ModelSinks, Models};
use crate::path::AssetPath;

impl Models {
    /// Puts `prepared`'s parts into the stores — under the handles a
    /// `previous` load of the same file gave them — and answers the asset.
    /// Without an image sink its images wait ([`Models::install_images`]),
    /// a `previous` load's kept meanwhile — none when the file has none.
    pub(super) fn install(
        &mut self,
        path: &AssetPath,
        prepared: Prepared,
        previous: Option<&ModelAsset>,
        sinks: &mut ModelSinks<'_>,
    ) -> ModelAsset {
        let Prepared {
            meshes,
            materials,
            images,
            dependencies,
            model,
        } = prepared;
        let said = self.warned.entry(path.clone()).or_default();
        for warning in &model.warnings {
            if said.insert(warning.clone()) {
                log::warn!("model {}: {warning}", path.as_str());
            }
        }
        self.record_dependencies(path, dependencies, false);

        // With no device the images wait, and the triangles do not: a
        // headless server's mesh colliders need only those.
        let images = match sinks.images.as_mut() {
            Some(sink) => {
                self.awaiting_images.remove(path);
                upload(&self.root, images, sink, &self.limits)
            }
            // A file with no images has nothing to wait for, and none of
            // an earlier load's to keep; one with images keeps what an
            // earlier load with a device uploaded until they are installed.
            None if images.is_empty() => {
                self.awaiting_images.remove(path);
                Vec::new()
            }
            None => {
                self.awaiting_images.insert(path.clone(), images.len());
                previous
                    .map(|asset| asset.images.clone())
                    .unwrap_or_default()
            }
        };
        let materials = materials
            .into_iter()
            .map(|(name, at, file)| ModelMaterial {
                handle: sinks.materials.insert_surface(&at, &file),
                name,
                path: at,
            })
            .collect();
        let mut kept = HashSet::new();
        let meshes = meshes
            .into_iter()
            .map(|(name, primitives)| ModelMesh {
                name,
                primitives: primitives
                    .into_iter()
                    .filter_map(|p| {
                        let mesh = sinks
                            .meshes
                            .insert_file(&p.path, p.data)
                            .map_err(|e| {
                                log::error!(
                                    "{} was checked and still refused: {e}",
                                    p.path.as_str()
                                )
                            })
                            .ok()?;
                        kept.insert(p.path.clone());
                        Some(ModelPrimitive {
                            path: p.path,
                            mesh,
                            material: p.material,
                        })
                    })
                    .collect(),
            })
            .collect();
        for gone in previous
            .into_iter()
            .flat_map(|asset| &asset.meshes)
            .flat_map(|mesh| &mesh.primitives)
            .filter(|p| !kept.contains(&p.path))
        {
            sinks.meshes.remove_file(&gone.path);
        }
        ModelAsset {
            meshes,
            materials,
            images,
            nodes: model.nodes,
            roots: model.roots,
            cameras: model.cameras,
            lights: model.lights,
            error: None,
        }
    }
}
