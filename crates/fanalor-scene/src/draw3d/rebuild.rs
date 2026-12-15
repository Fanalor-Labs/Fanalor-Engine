//! Rebuilding a draw list: the world's meshes and sprites gathered,
//! culled against the view, sorted and grouped.

use fanalor_ecs::World;
use fanalor_jobs::JobPool;
use fanalor_render::render3d::View3D;

use super::{cull, group, sprites, DrawList3D, Stores3D};
use crate::hierarchy::WorldTransforms3D;
use crate::mesh_instance3d::MeshInstance3D;

impl DrawList3D {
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
}
