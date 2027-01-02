//! A shot's decals, as the renderer takes them, and what is said once about
//! those left out.

use fanalor_assets::Textures;
use fanalor_render::render3d::{DECALS_PER_INSTANCE, MAX_DECALS};
use fanalor_render::Texture;
use fanalor_scene::draw3d::{CrowdedDecals3D, DecalList3D};

/// The pictures `list`'s decals name, in the order they name them.
pub(super) fn pictures<'a>(list: &DecalList3D, textures: &'a Textures) -> Vec<&'a Texture> {
    let pictures = list.pictures.iter();
    pictures.map(|&handle| textures.get(handle)).collect()
}

/// What was said of a world's decals: each once a session.
#[derive(Debug, Default)]
pub(super) struct DecalWarnings {
    meshes: bool,
    view: bool,
}

impl DecalWarnings {
    /// Says, with the count, that meshes are reached by more decals than
    /// one takes, and that a view has more than it lays; how many of the
    /// two it said now.
    pub fn say(&mut self, crowded: CrowdedDecals3D) -> usize {
        let meshes = crowded.meshes > 0 && !self.meshes;
        if meshes {
            self.meshes = true;
            log::warn!(
                "{} meshes are reached by more than {DECALS_PER_INSTANCE} decals (up to {}): each \
                 takes the {DECALS_PER_INSTANCE} of the highest order and, among equals, nearest \
                 the eye and the middle of the view, the rest left off it",
                crowded.meshes,
                crowded.most
            );
        }
        let view = crowded.dropped > 0 && !self.view;
        if view {
            self.view = true;
            log::warn!(
                "{} decals in view more than the {MAX_DECALS} a view lays: those of the lowest \
                 order and, among equals, farthest from the eye and the middle of the view are \
                 left out",
                crowded.dropped
            );
        }
        usize::from(meshes) + usize::from(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_over_a_cap_is_said_once() {
        let mut said = DecalWarnings::default();
        assert_eq!(said.say(CrowdedDecals3D::default()), 0);
        let crowded = CrowdedDecals3D {
            dropped: 0,
            meshes: 1,
            most: 17,
        };
        assert_eq!(said.say(crowded), 1);
        assert_eq!(said.say(crowded), 0);
        let both = CrowdedDecals3D {
            dropped: 3,
            ..crowded
        };
        assert_eq!(said.say(both), 1, "the view's is another");
        assert_eq!(said.say(CrowdedDecals3D::default()), 0);
        assert_eq!(said.say(both), 0);
    }
}
