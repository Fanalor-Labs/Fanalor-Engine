//! Prefab mode in context (stage 182): the document a prefab was opened
//! from, drawn around it at half strength, where its instance stood —
//! Unity's Prefab Mode "in context".
//!
//! The scene set aside (`swap.rs`) is spawned into a side world of its own
//! (stage 181, `fanalor_core::SideWorldSource::Loaded`), never the app's:
//! so nothing of it is picked, outlined, given a gizmo, ticked, saved into
//! the prefab, or touched by an undo. It stands so the instance's root
//! lands on the prefab's root as prefab mode spawns it — the root's own
//! turn and scale kept, its move zeroed (`prefab::placement`) — at
//! `M_p · W⁻¹`, `W` the instance root's world matrix and `M_p` the
//! opened root's; and the instance itself is left out of it: the prefab
//! is drawn there in its stead. A copy taken when it opens: Back drops it
//! and puts the scene back from its file, as in isolation.

use std::collections::HashSet;

use fanalor_core::{MergedWorld3D, SideWorldError, SideWorldId, SideWorldSource, UiFrame};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Affine3A;
use fanalor_scene::format::{entity_with_id, SceneFile};
use fanalor_scene::{hierarchy, prefab, PrefabPart, SceneId, Transform3D};

use crate::view3d::camera::ViewportCamera3D;

/// How strongly the scene around a prefab is drawn: each colour halved in
/// linear light (`MergedWorld3D::at_strength`).
pub(crate) const STRENGTH: f32 = 0.5;

/// Where an instance opened in context stands, taken from the scene before
/// it is set aside.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Anchor {
    /// The instance root's world matrix, `W`.
    at: Affine3A,
    /// The record of the prefab's file the instance's root is: the root
    /// prefab mode spawns, whose matrix `W` is carried onto.
    record: Option<SceneId>,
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
            at,
            record: world.get::<PrefabPart>(root).map(|part| part.record),
            instance,
        })
    }

    /// Where the scene stands around the prefab opened into `prefab`:
    /// `M_p · W⁻¹`, so the instance's root lands on the prefab's root `M_p`
    /// — which keeps the turn and scale the root was saved with. A root
    /// not found (an instance root with no record of its file, or a file
    /// changed since) is taken at the origin, unturned, and said so.
    pub(crate) fn placement(&self, prefab: &World) -> Affine3A {
        let root = self.record.and_then(|id| entity_with_id(prefab, id));
        let at_root = match root {
            Some(root) => hierarchy::world_matrix_3d(prefab, root),
            None => {
                log::warn!(
                    "the prefab's root is not the instance's record: the scene around it \
                     stands as if the root were at the origin, unturned"
                );
                Affine3A::IDENTITY
            }
        };
        at_root * self.at.inverse()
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
}

/// The scene drawn around the prefab being edited, while prefab mode is
/// in context.
#[derive(Debug, PartialEq)]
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
    /// `anchor`, into a side world of `host` standing at `placement`
    /// ([`Anchor::placement`]).
    pub(crate) fn open(
        host: &mut impl SideWorldHost,
        parked: &SceneFile,
        anchor: &Anchor,
        placement: Affine3A,
    ) -> Result<Self, String> {
        let source = SideWorldSource::Loaded(anchor.around(parked));
        let world = host
            .open_side_world(&source)
            .map_err(|e| format!("could not draw the scene around the prefab: {e}"))?;
        Ok(Self {
            world,
            placement,
            shown: true,
        })
    }

    /// The 3D view's camera `parked` seen from the prefab's frame: the eye
    /// and what it looked at carried by the placement, so the scene around
    /// the prefab is seen as it was — a turn about Y and a move kept
    /// exactly; a roll, which the view's camera has none of, dropped; a
    /// distance the placement scales past the camera's range clamped to
    /// it, and said so. `parked` as it was when the two do not make a view.
    pub(crate) fn camera(&self, parked: &ViewportCamera3D) -> ViewportCamera3D {
        let mut camera = *parked;
        let eye = self.placement.transform_point3(parked.eye());
        let target = self.placement.transform_point3(parked.pivot());
        if !camera.look_at(eye, target) {
            log::warn!("the view's camera could not be carried into the prefab's frame");
            return *parked;
        }
        let asked = eye.distance(target);
        if (camera.distance() - asked).abs() > 1.0e-3 * asked.max(1.0) {
            log::info!(
                "the view's camera, carried into the prefab's frame, stands {:.3} m from \
                 what it looks at, not {asked:.3} m: the view's range",
                camera.distance()
            );
        }
        camera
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
    pub(crate) fn close(self, host: &mut impl SideWorldHost) {
        if !host.drop_side_world(self.world) {
            log::warn!("the scene drawn around the prefab was closed already");
        }
    }
}

/// What a context's side world is opened in and dropped from: the frame in
/// the editor, a headless run in tests.
pub(crate) trait SideWorldHost {
    /// Opens `source` as a side world, as `UiFrame::open_side_world` does.
    fn open_side_world(&mut self, source: &SideWorldSource) -> Result<SideWorldId, SideWorldError>;
    /// Drops the side world `id`; whether it was open.
    fn drop_side_world(&mut self, id: SideWorldId) -> bool;
}

impl SideWorldHost for UiFrame<'_> {
    fn open_side_world(&mut self, source: &SideWorldSource) -> Result<SideWorldId, SideWorldError> {
        UiFrame::open_side_world(self, source)
    }

    fn drop_side_world(&mut self, id: SideWorldId) -> bool {
        UiFrame::drop_side_world(self, id)
    }
}

#[cfg(test)]
impl SideWorldHost for fanalor_core::Headless {
    fn open_side_world(&mut self, source: &SideWorldSource) -> Result<SideWorldId, SideWorldError> {
        fanalor_core::Headless::open_side_world(self, source)
    }

    fn drop_side_world(&mut self, id: SideWorldId) -> bool {
        fanalor_core::Headless::drop_side_world(self, id)
    }
}

#[cfg(test)]
mod tests;
