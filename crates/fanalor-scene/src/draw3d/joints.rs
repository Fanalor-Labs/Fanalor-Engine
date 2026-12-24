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

/// A skin's joints as found: from its `root` and `joints` as they were,
/// in the hierarchy as it was. Kept when the hierarchy changes, so finding
/// them again reuses its storage.
#[derive(Debug, Default)]
struct Found {
    root: u32,
    joints: Vec<String>,
    /// Each joint's entity, `None` for a path that names nothing.
    entities: Vec<Option<Entity>>,
    /// Which hierarchy they were found in ([`SkinJoints::hierarchy`]);
    /// `None` until they are found.
    hierarchy: Option<u64>,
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
    /// Counts the changes to the hierarchy `links` holds: joints found in
    /// another are found again.
    hierarchy: u64,
}

impl SkinJoints {
    /// Starts a rebuild of `world`, which has skins: every skin's joints
    /// are to be found again if the hierarchy is not the one they were
    /// found in, and the skins the last rebuild did not ask for are let go.
    pub(super) fn begin(&mut self, world: &World) {
        let last = self.rebuild;
        self.found.retain(|_, found| found.seen == last);
        self.rebuild = last.wrapping_add(1);
        if self.sync(world) {
            self.hierarchy = self.hierarchy.wrapping_add(1);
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
    /// Kept, it allocates nothing and calls no `find`. Found again, the
    /// skin's storage is reused and grows only for a skin met for the
    /// first time or more joints (or longer paths) than it has held; what
    /// `find` allocates is the caller's.
    pub(super) fn of(
        &mut self,
        entity: Entity,
        skin: &Skin3D,
        mut find: impl FnMut(&str) -> Option<Entity>,
    ) -> &[Option<Entity>] {
        let found = self.found.entry(entity).or_default();
        let edited = found.root != skin.root || found.joints != skin.joints;
        if edited {
            found.root = skin.root;
            found.joints.clone_from(&skin.joints);
        }
        if edited || found.hierarchy != Some(self.hierarchy) {
            found.hierarchy = Some(self.hierarchy);
            found.entities.clear();
            found
                .entities
                .extend(skin.joints.iter().map(|path| find(path)));
        }
        found.seen = self.rebuild;
        &found.entities
    }

    /// Brings the kept links and names to `world`'s, in place, and whether
    /// any differed. In the same order: a storage reordered with nothing
    /// changed reads as changed, which only finds the joints again.
    /// Unchanged, it allocates nothing and costs a pass over the parented
    /// entities: a liveness check, a name looked up and compared each.
    /// Changed, a slot's name storage is reused, so it allocates only where
    /// what is kept falls short: more parented entities than it has held, a
    /// name longer than its slot's storage holds, or a name in a slot that
    /// kept none.
    fn sync(&mut self, world: &World) -> bool {
        let Some(parents) = world.components::<Parent>() else {
            let changed = !self.links.is_empty();
            self.links.clear();
            return changed;
        };
        let names = world.components::<Name>();
        let mut changed = self.links.len() != parents.len();
        self.links.truncate(parents.len());
        for (i, (child, link)) in parents.iter().enumerate() {
            let parent = live_parent(world, link);
            let name = names.and_then(|names| names.get(child)).map(Name::as_str);
            let Some(kept) = self.links.get_mut(i) else {
                self.links.push(Link {
                    child,
                    parent,
                    name: name.map(str::to_owned),
                });
                continue;
            };
            if kept.child == child && kept.parent == parent && kept.name.as_deref() == name {
                continue;
            }
            changed = true;
            kept.child = child;
            kept.parent = parent;
            match (&mut kept.name, name) {
                (Some(kept), Some(name)) => {
                    kept.clear();
                    kept.push_str(name);
                }
                (kept, name) => *kept = name.map(str::to_owned),
            }
        }
        changed
    }
}

/// The parent `link` names, while it lives: what
/// [`parent_of`](crate::hierarchy::parent_of) answers.
fn live_parent(world: &World, link: &Parent) -> Option<Entity> {
    link.entity.filter(|&parent| world.is_alive(parent))
}
