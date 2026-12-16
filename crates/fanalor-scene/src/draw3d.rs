//! The draw list a 3D view turns the world into: the twin of
//! [`batch`](crate::batch) — every visible [`MeshInstance3D`], culled
//! against the view's frustum on the CPU, sorted and grouped into
//! instanced draws.
//!
//! **Order**: opaque and masked instances grouped by pipeline → material
//! → mesh, front to back within a mesh, the meshes of one pipeline and
//! material by their nearest instance — opaque draws front to back is what
//! lets the depth test reject hidden fragments early; then the blended,
//! back to front by view depth, since what blends over must come after what
//! it covers. Over [`JobPool`] when the list is long ([`PARALLEL_FROM`]).
//!
//! **Lights**: [`DrawList3D::light`] then gives each instance the lights
//! that matter most to it ([`lighting3d::pick`](crate::lighting3d::pick)).
//!
//! **Shadows**: [`DrawList3D::cast_shadows`] lists what casts into each
//! of the view's shadow cascades, in view or not.
//!
//! **Skins**: a mesh with a [`Skin3D`](crate::Skin3D) is culled by the
//! bounds of its posed joints and drawn alone, with its joint palette
//! ([`DrawList3D::skins`]).
//!
//! **Sprites**: every [`Sprite3D`](crate::Sprite3D) is a quad among the
//! meshes — `builtin:plane` placed for the view, through the
//! [`SpriteSurface3D`] its fields make — so it is culled, sorted, lit,
//! shadowed and picked as a mesh is ([`Stores3D`] finds its image).
//!
//! **UI panels**: every [`UiPanel3D`](crate::UiPanel3D) whose UI was drawn
//! into a texture ([`Stores3D::panels`]) is a quad the same way, through
//! the sprite surface its texture and modes make.

mod casters;
#[cfg(test)]
mod casters_tests;
mod cull;
mod group;
mod lights;
#[cfg(test)]
mod material_tests;
mod panels;
#[cfg(test)]
mod panels_tests;
mod skins;
#[cfg(test)]
mod skins_tests;
mod sprite_warnings;
mod sprites;
#[cfg(test)]
mod sprites_tests;
mod surface;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::ops::Range;

use fanalor_assets::{Atlases, Handle, Materials, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_jobs::JobPool;
use fanalor_render::render3d::{
    Aabb3, Instance3D, JointPalette3D, Mesh3D, View3D, Winding, MAX_CASCADES,
};

use crate::hierarchy::WorldTransforms3D;
use crate::mesh_instance3d::MeshInstance3D;

pub use lights::{Crowded3D, LIGHT_PARALLEL_FROM};
pub use panels::PanelPictures3D;
pub use surface::{DrawSurface3D, SpriteImages3D, SpriteSurface3D};

/// From how many instances culling is split across a [`JobPool`].
pub const PARALLEL_FROM: usize = 4096;

/// One instanced draw: `mesh` through `material`, once for each of the
/// list's `instances` — all of one winding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draw3D {
    /// The mesh drawn.
    pub mesh: Handle<Mesh3D>,
    /// Its surface: a material file's, a sprite's, or the default white
    /// standard.
    pub material: DrawSurface3D,
    /// Which of [`DrawList3D::instances`] draw it.
    pub instances: Range<u32>,
    /// Which way their fronts wind
    /// ([`Winding::of`](fanalor_render::render3d::Winding::of)): mirrored
    /// ones clockwise, flattened ones with no face culled.
    pub winding: Winding,
    /// Which of [`DrawList3D::skins`] bends it: a skinned mesh's draw has
    /// one instance. `None` for a rigid mesh.
    pub skin: Option<u32>,
}

/// What a 3D view draws this frame. Kept from frame to frame and rebuilt
/// in place, so its vectors are allocated once.
#[derive(Debug, Default)]
pub struct DrawList3D {
    /// The instances drawn, in draw order.
    pub instances: Vec<Instance3D>,
    /// The entity each of `instances` draws, beside it: what the editor's
    /// ID pass (stage 146) names a picked pixel by.
    pub entities: Vec<Entity>,
    /// The draws over them, in order.
    pub draws: Vec<Draw3D>,
    /// The shadow casters' instances, a cascade's after another's
    /// ([`cast_shadows`](Self::cast_shadows)).
    pub casters: Vec<Instance3D>,
    /// The draws over them.
    pub caster_draws: Vec<Draw3D>,
    /// Which of `caster_draws` each cascade draws, nearest first.
    pub cascade_draws: [Range<u32>; MAX_CASCADES],
    /// The joint palettes the skinned draws bend by, the view's and the
    /// casters' alike, each padded to the joints its mesh names.
    pub skins: Vec<JointPalette3D>,
    /// Last frame's palettes, kept for their storage while the next are
    /// posed.
    spare_skins: Vec<JointPalette3D>,
    /// Skins warned about once.
    warned_skins: skins::SkinWarnings,
    /// A cascade's casters sorted: order, mesh, candidate. Kept for its
    /// storage.
    caster_keys: Vec<(u64, u32, u32)>,
    /// Each instance's world box and light layers, beside it: what its
    /// lights are chosen by.
    reach: Vec<(Aabb3, u32)>,
    /// What this frame's rebuild looked at; kept for its storage.
    candidates: Vec<cull::Candidate>,
    /// The seen candidates' sort keys; kept for its storage.
    keys: Vec<group::Key>,
    /// The runs of one mesh the keys sort into; kept for its storage.
    runs: Vec<group::Run>,
    /// How many mesh and sprite instances the last rebuild culled.
    culled: usize,
    /// Entities already warned about, so a broken one is said once.
    warned: HashSet<Entity>,
    /// Entities whose material was warned about, once each.
    warned_materials: HashSet<Entity>,
    /// Sprites warned about, by entity and reason, while it holds.
    warned_sprites: sprite_warnings::SpriteWarnings,
    /// This frame's sprite surfaces and their slots; kept for its storage.
    sprite_slots: sprites::SpriteSlots,
}

/// What a 3D draw list is resolved against besides the world and the
/// view: the meshes, the surface materials, the images and atlases sprites
/// name, and the render texture the camera draws into, if it does.
pub struct Stores3D<'a> {
    /// Every mesh by handle; `builtin:plane` is what a sprite draws.
    pub meshes: &'a mut Meshes,
    /// The surface materials meshes name; `None` draws every mesh the
    /// default white standard.
    pub materials: Option<&'a Materials>,
    /// Where a sprite's image — or a material's, for `target` — is found
    /// by path. `None` draws a sprite with an image not at all.
    pub images: Option<&'a dyn SpriteImages3D>,
    /// The atlases sprites cut their frames from.
    pub atlases: Option<&'a Atlases>,
    /// The render texture the camera draws into: a mesh whose material
    /// samples it, and a sprite showing it, are left out — a camera never
    /// draws its own picture (stage 84's rule).
    pub target: Option<Handle<fanalor_render::Texture>>,
    /// Where each UI panel's texture is: `None` draws no panel.
    pub panels: Option<&'a dyn PanelPictures3D>,
}

impl<'a> Stores3D<'a> {
    /// Meshes and materials alone: no sprite with an image is drawn.
    pub fn new(meshes: &'a mut Meshes, materials: Option<&'a Materials>) -> Self {
        Self {
            meshes,
            materials,
            images: None,
            atlases: None,
            target: None,
            panels: None,
        }
    }
}

impl DrawList3D {
    /// The draw list of `world` through `view`, its meshes from `meshes`
    /// and its materials from `materials` (`None`: every mesh the default
    /// white standard).
    pub fn from_world(
        world: &World,
        view: &View3D,
        meshes: &mut Meshes,
        materials: Option<&Materials>,
        jobs: Option<&JobPool>,
    ) -> Self {
        let mut list = Self::default();
        list.rebuild(world, view, meshes, materials, jobs);
        list
    }

    /// Rebuilds the list in place for `world` through `view`, its meshes
    /// alone resolved: [`rebuild_from`](Self::rebuild_from) with
    /// [`Stores3D::new`].
    pub fn rebuild(
        &mut self,
        world: &World,
        view: &View3D,
        meshes: &mut Meshes,
        materials: Option<&Materials>,
        jobs: Option<&JobPool>,
    ) {
        self.rebuild_from(world, view, Stores3D::new(meshes, materials), jobs);
    }

    /// Rebuilds the list in place for `world` through `view`, against
    /// `stores`.
    pub fn rebuild_from(
        &mut self,
        world: &World,
        view: &View3D,
        stores: Stores3D<'_>,
        jobs: Option<&JobPool>,
    ) {
        self.instances.clear();
        self.entities.clear();
        self.reach.clear();
        self.draws.clear();
        self.cast_shadows(None);
        self.culled = 0;
        if world.components::<MeshInstance3D>().is_none()
            && world.components::<crate::Sprite3D>().is_none()
            && !crate::ui::root::has_panels(world)
        {
            self.candidates.clear();
            self.skins.clear();
            return;
        }
        let Stores3D {
            meshes,
            materials,
            images,
            atlases,
            target,
            panels,
        } = stores;
        let hidden = target.zip(images);
        // Where the frame draws them, between ticks when interpolated:
        // composed once for the meshes and the sprites.
        let transforms = WorldTransforms3D::drawn(world);
        cull::gather(
            (world, &transforms),
            meshes,
            (materials, hidden),
            &mut self.candidates,
            &mut self.warned,
            &mut self.warned_materials,
            (
                (&mut self.skins, &mut self.spare_skins),
                &mut self.warned_skins,
            ),
        );
        sprites::gather(
            world,
            &transforms,
            view,
            meshes,
            &sprites::SpriteInputs {
                images,
                atlases,
                target,
            },
            (&mut self.candidates, &mut self.sprite_slots),
            &mut self.warned_sprites,
        );
        panels::gather(
            (world, &transforms),
            view,
            meshes,
            panels,
            (&mut self.candidates, &mut self.sprite_slots),
            &mut self.warned_sprites,
        );
        cull::cull(&mut self.candidates, view, jobs);
        cull::report(&self.candidates, &mut self.warned);
        self.culled = self
            .candidates
            .iter()
            .filter(|c| c.instance.is_none())
            .count();
        group::group(
            &self.candidates,
            &mut self.keys,
            &mut self.runs,
            &mut self.instances,
            &mut self.entities,
            &mut self.reach,
            &mut self.draws,
        );
    }

    /// How many mesh instances the last rebuild left out: outside the
    /// view, collapsed to nothing, or broken.
    pub fn culled(&self) -> usize {
        self.culled
    }

    /// Whether there is nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.draws.is_empty()
    }
}
