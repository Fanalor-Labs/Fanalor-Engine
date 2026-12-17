//! Prefab mode in context (stage 182): the document a prefab was opened
//! from, drawn around it at half strength, where its instance stood —
//! Unity's Prefab Mode "in context".
//!
//! The scene set aside (`swap.rs`) is spawned into a side world of its own
//! (stage 181, `fanalor_core::SideWorldSource::Loaded`), never the app's:
//! so nothing of it is picked, outlined, given a gizmo, ticked, saved into
//! the prefab, or touched by an undo. It stands at the inverse of the
//! instance's world placement, the prefab being edited at the origin where
//! its root is saved — so the instance's place and the prefab's coincide
//! — and the instance itself is left out of it: the prefab is drawn there
//! in its stead. A copy taken when it opens: Back drops it and puts the
//! scene back from its file, as in isolation.

use std::collections::HashSet;

use fanalor_core::{MergedWorld3D, SideWorldId, SideWorldSource, UiFrame};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Affine3A;
use fanalor_scene::format::SceneFile;
use fanalor_scene::{hierarchy, prefab, SceneId, Transform3D};

use crate::view3d::camera::ViewportCamera3D;

/// How strongly the scene around a prefab is drawn: each colour halved in
/// linear light (`MergedWorld3D::at_strength`).
pub(crate) const STRENGTH: f32 = 0.5;

/// Where an instance opened in context stands, taken from the scene before
/// it is set aside.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Anchor {
    /// Where the scene stands around the prefab: the instance's world
    /// placement, inverted, so the instance's place is the prefab's origin.
    placement: Affine3A,
    /// The instance's records: left out of the scene drawn around it.
    instance: HashSet<SceneId>,
}

impl Anchor {
    /// The instance `entity` is part of, by its root. Refused for an entity
    /// of no instance, a root with no `Transform3D` — merging into a 2D
    /// view is not built (stage 181's Not yet) — or one collapsed flat,
    /// whose placement has no inverse.
    pub(crate) fn of(world: &World, entity: Entity) -> Result<Self, String> {
        let root = prefab::instance_root(world, entity)
            .ok_or("in context opens a prefab from one of its instances")?;
        if world.get::<Transform3D>(root).is_none() {
            return Err(
                "in context draws the scene in the 3D view; this instance is not 3D".to_owned(),
            );
        }
        let at = hierarchy::world_matrix_3d(world, root);
        if Transform3D::is_collapsed(&at) {
            return Err("the instance is scaled flat: there is no in context to stand".to_owned());
        }
        let instance = std::iter::once(root)
            .chain(hierarchy::descendants(world, root))
            .filter_map(|e| world.get::<SceneId>(e).copied())
            .collect();
        Ok(Self {
            placement: at.inverse(),
            instance,
        })
    }

    /// The scene `parked` without the instance, as the side world spawns it.
    fn around(&self, parked: &SceneFile) -> SceneFile {
        SceneFile {
            version: parked.version,
            entities: parked
                .entities
                .iter()
                .filter(|record| !self.instance.contains(&record.id))
                .cloned()
                .collect(),
        }
    }

    /// The 3D view's camera `parked` seen from the prefab's frame: the eye
    /// and what it looked at carried by the anchor's placement, so the
    /// scene around the prefab is seen as it was — a turn about Y and a
    /// move kept exactly; a roll, which the view's camera has none of,
    /// dropped. `parked` as it was when the two do not make a view.
    pub(crate) fn camera(&self, parked: &ViewportCamera3D) -> ViewportCamera3D {
        let mut camera = *parked;
        let eye = self.placement.transform_point3(parked.eye());
        let target = self.placement.transform_point3(parked.pivot());
        if !camera.look_at(eye, target) {
            return *parked;
        }
        camera
    }
}

/// The scene drawn around the prefab being edited, while prefab mode is
/// in context.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct InContext {
    /// The side world holding the scene.
    world: SideWorldId,
    /// Where it stands around the prefab.
    placement: Affine3A,
    /// Whether it is drawn: the prefab bar's toggle back to isolation
    /// keeps it open, so it shows again at once.
    pub(crate) shown: bool,
}

impl InContext {
    /// Spawns `parked`, the scene set aside, without the instance at
    /// `anchor`, into a side world standing where the anchor says.
    pub(crate) fn open(
        frame: &mut UiFrame<'_>,
        parked: &SceneFile,
        anchor: &Anchor,
    ) -> Result<Self, String> {
        let source = SideWorldSource::Loaded(anchor.around(parked));
        let world = frame
            .open_side_world(&source)
            .map_err(|e| format!("could not draw the scene around the prefab: {e}"))?;
        Ok(Self {
            world,
            placement: anchor.placement,
            shown: true,
        })
    }

    /// What the 3D view merges this frame: the scene at [`STRENGTH`], or
    /// nothing while toggled off.
    pub(crate) fn merged(&self) -> Option<MergedWorld3D> {
        self.shown.then(|| {
            MergedWorld3D::at_strength(self.world, STRENGTH).with_placement(self.placement)
        })
    }

    /// Drops the side world: its entities now, the models only it named
    /// before the next frame draws.
    pub(crate) fn close(self, frame: &mut UiFrame<'_>) {
        frame.drop_side_world(self.world);
    }
}

#[cfg(test)]
mod tests;
