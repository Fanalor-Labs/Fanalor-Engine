//! The warnings a [`Sprite3D`](crate::Sprite3D) — or a UI panel's quad,
//! an emitter or a decal — can draw, each said once
//! while it holds and said again if it comes back after being put right.

use std::collections::HashSet;

use fanalor_ecs::Entity;

/// Why a sprite is not drawn as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum SpriteWarning {
    /// Its pixel size draws nothing: not drawn.
    PixelSize,
    /// Its 3D transform is not finite: not drawn.
    Transform,
    /// Its frame is past its atlas's last: drawn as the placeholder.
    Frame,
    /// A [`UiPanel3D`](crate::UiPanel3D)'s 3D transform is not finite: not
    /// drawn.
    PanelTransform,
    /// A [`ParticleEmitter3D`](crate::ParticleEmitter3D)'s 3D transform is
    /// not finite: its particles are not drawn.
    EmitterTransform,
    /// A [`Decal3D`](crate::Decal3D)'s 3D transform or its size is not
    /// finite: not drawn.
    Decal,
}

/// The sprite warnings said, by entity and reason, so one entity's three
/// are told apart. Only what held at the last gather is kept: a sprite
/// put right, or despawned, is forgotten, so the set never outgrows the
/// broken sprites, and one broken again is said again.
#[derive(Debug, Default)]
pub(super) struct SpriteWarnings {
    /// What held at the last gather.
    said: HashSet<(Entity, SpriteWarning)>,
    /// What holds at this one.
    now: HashSet<(Entity, SpriteWarning)>,
}

impl SpriteWarnings {
    /// Starts a gather: what held at the last one is what has been said.
    pub(super) fn begin(&mut self) {
        std::mem::swap(&mut self.said, &mut self.now);
        self.now.clear();
    }

    /// Records that `why` holds for `entity`, and whether to say so: not
    /// when it held at the last gather too.
    pub(super) fn first(&mut self, entity: Entity, why: SpriteWarning) -> bool {
        self.now.insert((entity, why));
        !self.said.contains(&(entity, why))
    }
}

#[cfg(test)]
mod tests {
    use fanalor_ecs::World;

    use super::*;

    #[test]
    fn each_reason_is_said_once_while_it_holds_and_again_when_it_returns() {
        let mut world = World::new();
        let (a, b) = (world.spawn(), world.spawn());
        let mut warned = SpriteWarnings::default();
        warned.begin();
        assert!(warned.first(a, SpriteWarning::PixelSize));
        // Another reason, or another entity, is its own warning.
        assert!(warned.first(a, SpriteWarning::Frame));
        assert!(warned.first(b, SpriteWarning::PixelSize));
        warned.begin();
        assert!(!warned.first(a, SpriteWarning::PixelSize));
        assert!(!warned.first(a, SpriteWarning::Frame));
        // `b` put right (or despawned): not seen this gather, forgotten.
        warned.begin();
        assert!(!warned.first(a, SpriteWarning::PixelSize));
        assert!(warned.first(b, SpriteWarning::PixelSize));
        assert_eq!(warned.said.len(), 2, "only what held: {:?}", warned.said);
    }
}
