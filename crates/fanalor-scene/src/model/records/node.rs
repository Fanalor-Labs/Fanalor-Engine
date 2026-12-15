//! One record per glTF node: what a node of the outline becomes in the
//! model's scene file.

use std::collections::HashSet;

use fanalor_assets::fanalor_gltf::{Node, Outline, Skin};
use fanalor_assets::{AssetPath, MeshPath, ModelColliders, ModelImport, ModelLabel};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};

use super::super::node_names::NodeNames;
use super::super::parts::{insert_camera, insert_light};
use super::super::record_path::{child_id, primitive_name, primitive_segment, UNNAMED};
use crate::format::SceneError;
use crate::{
    Collider3D, ColliderShape3D, MeshInstance3D, Name, Parent, SceneId, Skin3D, Transform3D,
};

mod named;

pub use named::colliders_from_names;
use named::{Plan, Unfitted};

/// A scene file being built: what it reads, the entities made, their ids,
/// and what is warned about once at the end.
pub(super) struct Build<'a> {
    pub(super) model: &'a AssetPath,
    pub(super) outline: &'a Outline,
    /// The file's skins; empty when they could not be read.
    pub(super) skins: &'a [Skin],
    /// Each node's path from the root, as a clip names it — filled only
    /// when a node is skinned.
    pub(super) joint_paths: Vec<Option<String>>,
    /// Each node's entity name and what its name asks for.
    pub(super) names: NodeNames,
    pub(super) import: &'a ModelImport,
    pub(super) world: World,
    pub(super) made: Vec<Entity>,
    pub(super) ids: HashSet<SceneId>,
    /// Point and spot lights the file gave no range.
    pub(super) no_range: usize,
    /// Cameras with a value the view cannot draw, replaced.
    pub(super) cameras_fixed: usize,
    /// Joints no path reaches, written by their name alone.
    pub(super) joints_unnamed: usize,
    /// Skinned primitives whose skin was not read: drawn unbent.
    pub(super) skins_unread: usize,
    /// Nodes named for collision with no mesh: they make nothing.
    pub(super) named_without_mesh: usize,
    /// `UCP_` nodes lying along x or z, each a hull instead.
    pub(super) capsules_lying: usize,
    /// Nodes named for a fitted shape whose bounds the file does not
    /// declare, each a hull instead.
    pub(super) unbounded: usize,
    /// `UBX_` nodes flat along an axis, given a least thickness.
    pub(super) thickened: usize,
}

impl Build<'_> {
    /// An entity with `id`, `name` and `transform`; refused when another
    /// record already has `id`.
    pub(super) fn spawn(
        &mut self,
        id: SceneId,
        name: String,
        transform: Transform3D,
    ) -> Result<Entity, SceneError> {
        if !self.ids.insert(id) {
            return Err(SceneError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "two records of {} share the id {id:?} (\"{name}\" and an earlier one); \
                     rename a node to tell them apart",
                    self.model.as_str()
                ),
            )));
        }
        let entity = self.world.spawn();
        self.world.insert(entity, id);
        self.world.insert(entity, Name::new(name));
        self.world.insert(entity, transform);
        self.made.push(entity);
        Ok(entity)
    }

    /// The outline's node `index` with `id` under the record `parent`,
    /// `depth` below the root, and its extra primitives under it. A node
    /// named for collision is named as [`NodeNames`] says, and its mesh
    /// collides as its name asks — drawn, or not at all.
    pub(super) fn node(
        &mut self,
        index: usize,
        id: SceneId,
        parent: SceneId,
        depth: u32,
    ) -> Result<(), SceneError> {
        let outline = self.outline;
        let node = &outline.nodes[index];
        let named = self.names.collision[index];
        let name = self.names.names[index].clone();
        let name = name.as_str();
        let transform = Transform3D {
            translation: Vec3::from_array(node.translation),
            rotation: unit_rotation(node.rotation),
            scale: Vec3::from_array(node.scale),
        };
        let entity = self.spawn(id, name.to_owned(), transform)?;
        self.world.insert(entity, Parent::new(parent));

        let scale = self.import.scale;
        if let Some(light) = node.light.and_then(|l| self.outline.lights.get(l)) {
            if !insert_light(&mut self.world, entity, light, scale) {
                self.no_range += 1;
            }
        }
        if let Some(camera) = node.camera.and_then(|c| self.outline.cameras.get(c)) {
            if !insert_camera(&mut self.world, entity, camera, scale) {
                self.cameras_fixed += 1;
            }
        }
        let Some((mesh_index, mesh)) = node
            .mesh
            .and_then(|m| self.outline.meshes.get(m).map(|mesh| (m, mesh)))
        else {
            self.named_without_mesh += usize::from(named.is_some());
            return Ok(());
        };
        let drawn = named.is_none_or(|kind| kind.drawn());
        let scale = Vec3::from_array(node.scale);
        // Whether each primitive collides by its triangles or its hull.
        let per_primitive = match named.map(|kind| named::plan(kind, mesh, scale)) {
            // A render mesh its own collision meshes stand for collides by
            // them alone.
            None if self.names.paired[index] => None,
            None => self.import_convex(),
            Some(Plan::PerPrimitive { convex }) => Some(convex),
            Some(Plan::Fitted {
                collider,
                thickened,
            }) => {
                self.world.insert(entity, collider);
                self.thickened += usize::from(thickened);
                None
            }
            Some(Plan::HullInstead(why)) => {
                match why {
                    Unfitted::Lying => self.capsules_lying += 1,
                    Unfitted::NoBounds => self.unbounded += 1,
                }
                Some(true)
            }
        };
        for (n, primitive) in mesh.primitives.iter().enumerate() {
            let path = MeshPath::File(
                ModelLabel::Primitive {
                    mesh: mesh_index,
                    primitive: primitive.index,
                }
                .path(self.model),
            );
            let collider = per_primitive.map(|convex| {
                Collider3D::new(ColliderShape3D::Mesh {
                    mesh: path.clone(),
                    convex,
                })
            });
            let instance = drawn.then(|| MeshInstance3D {
                material: self.material(primitive.material),
                ..MeshInstance3D::new(path)
            });
            if instance.is_none() && collider.is_none() {
                continue;
            }
            let (target, below) = if n == 0 {
                (entity, depth)
            } else {
                let extra = self.spawn(
                    child_id(id, &primitive_segment(primitive.index)),
                    primitive_name(name, primitive.index),
                    Transform3D::default(),
                )?;
                self.world.insert(extra, Parent::new(id));
                (extra, depth + 1)
            };
            if let Some(instance) = instance {
                self.world.insert(target, instance);
                if let Some(skin) = self.skin(node, below) {
                    self.world.insert(target, skin);
                }
            }
            if let Some(collider) = collider {
                self.world.insert(target, collider);
            }
        }
        Ok(())
    }

    /// The skin of `node`'s primitives on an entity `depth` below the
    /// root: `None` for a node with no skin, or one whose skin was not
    /// read (counted). Joints in a skin come from the file's own order, so
    /// a mesh's joint indices name them.
    fn skin(&mut self, node: &Node, depth: u32) -> Option<Skin3D> {
        let index = node.skin?;
        let Some(skin) = self.skins.get(index) else {
            self.skins_unread += 1;
            return None;
        };
        let joints = skin
            .joints
            .iter()
            .map(
                |&joint| match self.joint_paths.get(joint).cloned().flatten() {
                    Some(path) => path,
                    None => {
                        self.joints_unnamed += 1;
                        // Its entity's name, as a path would have named it.
                        self.names
                            .names
                            .get(joint)
                            .cloned()
                            .unwrap_or_else(|| UNNAMED.to_owned())
                    }
                },
            )
            .collect();
        Some(Skin3D {
            root: depth,
            joints,
            inverse_binds: skin.inverse_binds.clone(),
        })
    }

    /// Whether the import settings collide a plain node's primitives by
    /// their hulls (`Some(true)`), their triangles, or not at all: a
    /// collider beside each `MeshInstance3D`. Under a body the 3D world
    /// makes them its compound; with no body above them, a static level
    /// (docs/decisions/3d-overview.md, "Bodies, children and compounds").
    fn import_convex(&self) -> Option<bool> {
        match self.import.colliders {
            ModelColliders::None => None,
            ModelColliders::Convex => Some(true),
            ModelColliders::Mesh => Some(false),
        }
    }

    /// The material a primitive is drawn with: the import settings' for
    /// its name, else the file's own sub-asset, else the default.
    fn material(&self, index: Option<usize>) -> Option<AssetPath> {
        let index = index?;
        let named = self
            .outline
            .materials
            .get(index)
            .and_then(|name| name.as_deref())
            .and_then(|name| self.import.materials.get(name));
        Some(
            named
                .cloned()
                .unwrap_or_else(|| ModelLabel::Material(index).path(self.model)),
        )
    }
}

/// `rotation` as a unit quaternion; the identity when it has no direction.
/// The parser hands over unit rotations, and an outline built by hand
/// is held to the same.
fn unit_rotation(rotation: [f32; 4]) -> Quat {
    let q = Quat::from_array(rotation);
    let length = q.length();
    if length.is_finite() && length > 1e-6 {
        q / length
    } else {
        Quat::IDENTITY
    }
}

mod warnings;

#[cfg(test)]
mod tests;
