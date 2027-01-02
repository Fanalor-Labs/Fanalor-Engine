//! What Create ▸ 3D offers: one table, read by the hierarchy's Create menu
//! and the Scene menu alike, so the two cannot drift apart.
//!
//! Godot's "Add Node" dialog and Unity's GameObject ▸ 3D Object menu are
//! one list each, reached from more than one place; this is that list.

use fanalor_assets::BuiltinMesh;
use fanalor_ecs::{Entity, World};
use fanalor_scene::particles3d::presets::Preset3D;
use fanalor_scene::{
    Camera3D, Decal3D, DirectionalLight3D, Environment3D, MeshInstance3D, ParticleEmitter3D,
    PointLight3D, SpotLight3D, Sprite3D, Transform3D, UiPanel3D,
};

use super::entities3d::{
    camera_3d, decal_3d, empty_3d, environment_3d, light_3d, mesh_3d, particles_3d, point_light_3d,
    spot_light_3d, sprite_3d, title, ui_panel_3d,
};

/// One entry of the Create ▸ 3D list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Item3D {
    /// An entity with a `Transform3D` and nothing else, to parent under.
    Empty,
    /// A `Camera3D` framing the origin.
    Camera,
    /// A `DirectionalLight3D`, the sun.
    DirectionalLight,
    /// A `PointLight3D` at head height.
    PointLight,
    /// A `SpotLight3D` shining straight down.
    SpotLight,
    /// The world's `Environment3D`.
    Environment,
    /// A `Sprite3D` turning toward the camera.
    Sprite,
    /// A `UiPanel3D` standing up, for UI rects to go under.
    UiPanel,
    /// A `Decal3D` lying on the ground.
    Decal,
    /// A `ParticleEmitter3D` started from a preset, over the ground.
    Particles(Preset3D),
    /// A `MeshInstance3D` of a built-in mesh, standing on the ground.
    Mesh(BuiltinMesh),
}

impl Item3D {
    /// Every item, in the order the menus show them: the entities that are
    /// not meshes, the particles' presets, then one per built-in mesh.
    pub(crate) fn all() -> impl Iterator<Item = Self> {
        [
            Self::Empty,
            Self::Camera,
            Self::DirectionalLight,
            Self::PointLight,
            Self::SpotLight,
            Self::Environment,
            Self::Sprite,
            Self::UiPanel,
            Self::Decal,
        ]
        .into_iter()
        .chain(Preset3D::ALL.map(Self::Particles))
        .chain(BuiltinMesh::ALL.map(Self::Mesh))
    }

    /// The button's text.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Empty => "Empty",
            Self::Camera => "Camera",
            Self::DirectionalLight => "Directional Light",
            Self::PointLight => "Point Light",
            Self::SpotLight => "Spot Light",
            Self::Environment => "Environment",
            Self::Sprite => "Sprite",
            Self::UiPanel => "UI Panel",
            Self::Decal => "Decal",
            Self::Particles(Preset3D::Fire) => "Fire",
            Self::Particles(Preset3D::Smoke) => "Smoke",
            Self::Particles(Preset3D::Dust) => "Dust",
            Self::Particles(Preset3D::Sparks) => "Sparks",
            Self::Mesh(mesh) => title(mesh),
        }
    }

    /// What the button makes, and where. Component names are spelled by
    /// their `NAME`, so a rename reaches the menu too.
    pub(crate) fn hover(self) -> String {
        match self {
            Self::Empty => format!(
                "an entity with a {} at the origin, to parent 3D under",
                Transform3D::NAME
            ),
            Self::Camera => format!(
                "a {} 5 m back and 2 m up, looking at the origin",
                Camera3D::NAME
            ),
            Self::DirectionalLight => format!(
                "a {} shining down from the upper right, ahead",
                DirectionalLight3D::NAME
            ),
            Self::PointLight => format!("a {} 2 m up, its reach 5 m", PointLight3D::NAME),
            Self::SpotLight => format!("a {} 3 m up, shining straight down", SpotLight3D::NAME),
            Self::Environment => format!(
                "the world's {}: its ambient, background and fog",
                Environment3D::NAME
            ),
            Self::Sprite => format!(
                "a {} 1 m up, turned about Y toward the camera",
                Sprite3D::NAME
            ),
            Self::UiPanel => format!(
                "a 1 × 0.5 m {} 1 m up facing +Z: UI rects under it draw on it",
                UiPanel3D::NAME
            ),
            Self::Decal => format!(
                "a {} at the origin: a 2 m disc laid on the ground under it, \
                 or the picture given to it",
                Decal3D::NAME
            ),
            Self::Particles(preset) => {
                format!("a {}: {}", ParticleEmitter3D::NAME, preset.about())
            }
            Self::Mesh(mesh) => {
                format!("a {} of builtin:{}", MeshInstance3D::NAME, mesh.name())
            }
        }
    }

    /// The undo entry the spawn is recorded as.
    pub(crate) fn undo_label(self) -> &'static str {
        match self {
            Self::Empty => "Create 3D empty",
            Self::Camera => "Create 3D camera",
            Self::DirectionalLight => "Create 3D light",
            Self::PointLight => "Create point light",
            Self::SpotLight => "Create spot light",
            Self::Environment => "Create environment",
            Self::Sprite => "Create 3D sprite",
            Self::UiPanel => "Create UI panel",
            Self::Decal => "Create decal",
            Self::Particles(_) => "Create 3D particles",
            Self::Mesh(_) => "Create 3D mesh",
        }
    }

    /// Whether the item is a particle preset: the menus hold those in a
    /// submenu of their own.
    pub(crate) fn is_particles(self) -> bool {
        matches!(self, Self::Particles(_))
    }

    /// Whether the item is a built-in mesh: the menus set those apart.
    pub(crate) fn is_mesh(self) -> bool {
        matches!(self, Self::Mesh(_))
    }

    /// Makes the entity: a `Transform3D`, never a `Transform2D`.
    pub(crate) fn spawn(self, world: &mut World) -> Entity {
        match self {
            Self::Empty => empty_3d(world),
            Self::Camera => camera_3d(world),
            Self::DirectionalLight => light_3d(world),
            Self::PointLight => point_light_3d(world),
            Self::SpotLight => spot_light_3d(world),
            Self::Environment => environment_3d(world),
            Self::Sprite => sprite_3d(world),
            Self::UiPanel => ui_panel_3d(world),
            Self::Decal => decal_3d(world),
            Self::Particles(preset) => particles_3d(world, preset),
            Self::Mesh(mesh) => mesh_3d(world, mesh),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use fanalor_scene::{Name, SceneId, Transform2D};

    use super::*;

    #[test]
    fn the_table_holds_eighteen_items_each_named_once() {
        let items: Vec<Item3D> = Item3D::all().collect();
        assert_eq!(items.len(), 18);
        let labels: HashSet<&str> = items.iter().map(|item| item.label()).collect();
        assert_eq!(labels.len(), 18, "{labels:?}");
        for mesh in BuiltinMesh::ALL {
            assert!(items.contains(&Item3D::Mesh(mesh)), "{mesh:?} is offered");
        }
        for preset in Preset3D::ALL {
            assert!(items.contains(&Item3D::Particles(preset)), "{preset:?}");
        }
    }

    #[test]
    fn every_item_spawns_3d_and_never_2d() {
        let mut world = World::new();
        for item in Item3D::all() {
            let entity = item.spawn(&mut world);
            assert!(world.get::<Transform3D>(entity).is_some(), "{item:?}");
            assert!(world.get::<Transform2D>(entity).is_none(), "{item:?}");
            assert!(world.get::<SceneId>(entity).is_some(), "{item:?}");
            assert!(world.get::<Name>(entity).is_some(), "{item:?}");
        }
        assert_eq!(world.query::<Transform3D>().count(), 18);
        assert_eq!(world.query::<Transform2D>().count(), 0);
    }
}
