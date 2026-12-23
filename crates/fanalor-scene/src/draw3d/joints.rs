//! One world's skins' joints as entities, kept from rebuild to rebuild:
//! a joint's path is walked from its root, name by name, only when the
//! skin or the hierarchy it was found in has changed (#250). Unity's
//! `SkinnedMeshRenderer.bones` and Bevy's `SkinnedMesh` keep the joints
//! the same way; here they are found again rather than told of a change,
//! since the world keeps no record of one.
//!
//! **What finding reads, kept to compare**: every entity with a
//! [`Parent`], its parent while that one lives, and its [`Name`] — all a
//! path resolves through ([`Children`](crate::keyframes::target::Children))
//! and a skin's root is counted up by ([`skin_root`](crate::skin3d::skin_root)).
//! Compared whole each rebuild: an entity renamed, reparented, despawned
//! or spawned with a parent — a joint's slot reused under a new
//! generation, a prefab swapped, a scene or a hot reload's world rebuilt
//! — and every skin's joints are found again. Each skin's own `root` and
//! `joints` are compared before its joints are reused.

use std::collections::HashMap;

use fanalor_ecs::{Entity, World};

use crate::hierarchy::Parent;
use crate::name::Name;
use crate::skin3d::Skin3D;

/// A parented entity as finding saw it.
#[derive(Debug, PartialEq)]
struct Link {
    child: Entity,
    /// Its parent, `None` where the link names none or a dead entity.
    parent: Option<Entity>,
    name: Option<String>,
}

/// A skin's joints as found: from its `root` and `joints` as they were.
/// The default is right for the default skin — no joints, none found.
#[derive(Debug, Default)]
struct Found {
    root: u32,
    joints: Vec<String>,
    /// Each joint's entity, `None` for a path that names nothing.
    entities: Vec<Option<Entity>>,
    /// The rebuild that last asked for it.
    seen: u64,
}

/// One world's skins' joints, by the skinned entity, and the hierarchy
/// they were found in.
#[derive(Debug, Default)]
pub(super) struct SkinJoints {
    links: Vec<Link>,
    found: HashMap<Entity, Found>,
    /// Counts rebuilds: a skin not asked for in the last is let go.
    rebuild: u64,
}

impl SkinJoints {
    /// Starts a rebuild of `world`, which has skins: every joint found is
    /// let go if the hierarchy is not the one they were found in, and the
    /// skins the last rebuild did not ask for are.
    pub(super) fn begin(&mut self, world: &World) {
        let last = self.rebuild;
        self.found.retain(|_, found| found.seen == last);
        self.rebuild = last.wrapping_add(1);
        if !self.same_hierarchy(world) {
            self.found.clear();
            self.links.clear();
            let names = world.components::<Name>();
            self.links
                .extend(world.query::<Parent>().map(|(child, link)| {
                    Link {
                        child,
                        parent: live_parent(world, link),
                        name: names
                            .and_then(|names| names.get(child))
                            .map(|name| name.as_str().to_owned()),
                    }
                }));
        }
    }

    /// Lets every joint go: for a world with no skin, so nothing is kept
    /// that the next skin would have to compare.
    pub(super) fn clear(&mut self) {
        self.found.clear();
        self.links.clear();
    }

    /// Whether nothing is kept.
    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.links.is_empty() && self.found.is_empty()
    }

    /// `entity`'s joints for `skin`, in its order: kept from an earlier
    /// rebuild while its `root` and `joints` are the same, else found by
    /// `find` — the entity a path names, `None` when it names nothing.
    pub(super) fn of(
        &mut self,
        entity: Entity,
        skin: &Skin3D,
        mut find: impl FnMut(&str) -> Option<Entity>,
    ) -> &[Option<Entity>] {
        let found = self.found.entry(entity).or_default();
        if found.root != skin.root || found.joints != skin.joints {
            found.root = skin.root;
            found.joints.clone_from(&skin.joints);
            found.entities.clear();
            found
                .entities
                .extend(skin.joints.iter().map(|path| find(path)));
        }
        found.seen = self.rebuild;
        &found.entities
    }

    /// Whether `world`'s links and names are the ones kept, in the same
    /// order: a storage reordered with nothing changed reads as changed,
    /// which only finds the joints again.
    fn same_hierarchy(&self, world: &World) -> bool {
        let Some(parents) = world.components::<Parent>() else {
            return self.links.is_empty();
        };
        if parents.len() != self.links.len() {
            return false;
        }
        let names = world.components::<Name>();
        parents
            .iter()
            .zip(&self.links)
            .all(|((child, link), kept)| {
                kept.child == child
                    && kept.parent == live_parent(world, link)
                    && kept.name.as_deref()
                        == names.and_then(|names| names.get(child)).map(Name::as_str)
            })
    }
}

/// The parent `link` names, while it lives: what
/// [`parent_of`](crate::hierarchy::parent_of) answers.
fn live_parent(world: &World, link: &Parent) -> Option<Entity> {
    link.entity.filter(|&parent| world.is_alive(parent))
}
