//! Which entities of a storage may have changed since a reader last asked.
//!
//! A structure kept beside the world — a tree of the colliders' bounds — is
//! only right while nothing it was made from has changed. Bevy stamps every
//! component with the tick it was written in and a reader scans the stamps;
//! here a storage keeps a **log** of the entities written, and a reader
//! remembers how far down it has read ([`ChangeCursor`]): what one entity's
//! move costs a reader does not grow with how many entities there are.
//!
//! **Handed out is changed.** An entity is logged when a component is
//! inserted, removed or lent mutably, not when a value differs: nothing
//! sees what is written through a `&mut`. It errs one way only — a reader
//! may look at an entity again for nothing, never miss one — because every
//! way to write a component goes through the storage, and a borrow that
//! writes ends before anyone can read.
//!
//! **Only for who asks.** A storage nobody has asked keeps no log and pays
//! one short call per write. The log starts at the first
//! [`changes`](crate::SparseSet::changes), which therefore cannot say what
//! changed before it.

use std::sync::{Arc, OnceLock};

use crate::entity::Entity;

/// The fewest entries a log keeps before it drops its older half.
const SHORTEST: usize = 256;

/// How far a reader has read one storage's changes. A new one has read
/// nothing; one used on another storage — another world's, or the one made
/// after [`World::clear`](crate::World::clear) — has read nothing of it.
#[derive(Debug, Clone, Default)]
pub struct ChangeCursor {
    /// The log read, kept alive so no other can take its address, and how
    /// many entries of it were read.
    read: Option<(Arc<()>, u64)>,
}

/// The log of one storage, once someone has asked for it.
#[derive(Debug, Default)]
pub(crate) struct ChangeLog(OnceLock<Log>);

/// A copied storage is another storage: a cursor on the first says nothing
/// about it.
impl Clone for ChangeLog {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// The entities written, oldest first, the oldest of all forgotten.
#[derive(Debug)]
struct Log {
    /// Which log this is, by address.
    id: Arc<()>,
    /// How many entries came before `written`.
    before: u64,
    written: Vec<Entity>,
}

impl ChangeLog {
    /// Notes that `entity`'s component, one of `len`, was written. Out of
    /// line, like [`note_all`](Self::note_all): every component type has
    /// its own copy of what calls these, and a web build carries them all.
    #[inline(never)]
    pub(crate) fn note(&mut self, entity: Entity, len: usize) {
        if let Some(log) = self.0.get_mut() {
            log.note(entity, len);
        }
    }

    /// Notes that every component may have been: every reader has to look
    /// at them all.
    #[inline(never)]
    pub(crate) fn note_all(&mut self) {
        if let Some(log) = self.0.get_mut() {
            log.note_all();
        }
    }

    /// What was noted since `cursor`, now read up to here; `None` when that
    /// cannot be said.
    pub(crate) fn since(&self, cursor: &mut ChangeCursor) -> Option<&[Entity]> {
        let log = self.0.get_or_init(|| Log {
            id: Arc::new(()),
            before: 0,
            written: Vec::new(),
        });
        let end = log.end();
        match &mut cursor.read {
            Some((id, read)) if Arc::ptr_eq(id, &log.id) => {
                let from = std::mem::replace(read, end).checked_sub(log.before)?;
                log.written.get(from as usize..)
            }
            other => {
                *other = Some((Arc::clone(&log.id), end));
                None
            }
        }
    }
}

impl Log {
    /// How many entries there have been.
    fn end(&self) -> u64 {
        self.before + self.written.len() as u64
    }

    /// Forgets every entry, and that there was one more: every reader is
    /// then behind.
    fn note_all(&mut self) {
        self.before = self.end() + 1;
        self.written.clear();
    }

    /// Adds `entity`. Past twice the `len` components there are, looking at
    /// them all is less work than reading on, so the older half goes: a log
    /// nobody reads any more stays that long.
    fn note(&mut self, entity: Entity, len: usize) {
        if self.written.len() >= SHORTEST.max(2 * len) {
            let old = self.written.len() / 2;
            self.written.drain(..old);
            self.before += old as u64;
        }
        self.written.push(entity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;

    /// A world of `count` entities with a number each.
    fn numbers(count: usize) -> (World, Vec<Entity>) {
        let mut world = World::new();
        let entities = (0..count)
            .map(|n| {
                let entity = world.spawn();
                world.insert(entity, n);
                entity
            })
            .collect();
        (world, entities)
    }

    /// What `cursor` has not read of `world`'s numbers.
    fn read(world: &World, cursor: &mut ChangeCursor) -> Option<Vec<Entity>> {
        let numbers = world.components::<usize>().expect("a number");
        numbers.changes(cursor).map(<[Entity]>::to_vec)
    }

    #[test]
    fn every_way_to_write_is_seen_once_by_each_reader() {
        let (mut world, e) = numbers(4);
        let (mut one, mut two) = (ChangeCursor::default(), ChangeCursor::default());
        assert_eq!(read(&world, &mut one), None, "it had read nothing");
        assert_eq!(read(&world, &mut one), Some(vec![]));
        assert_eq!(read(&world, &mut two), None);

        world.insert(e[0], 10_usize);
        *world.get_mut::<usize>(e[1]).expect("there") = 11;
        world.remove::<usize>(e[2]);
        world.despawn(e[3]);
        let new = world.spawn();
        world.insert(new, 12_usize);
        let written = vec![e[0], e[1], e[2], e[3], new];
        assert_eq!(read(&world, &mut one), Some(written.clone()));
        assert_eq!(read(&world, &mut one), Some(vec![]), "read once");
        assert_eq!(read(&world, &mut two), Some(written), "and by the other");

        // The entity read last, written again.
        world.get_mut::<usize>(new);
        assert_eq!(read(&world, &mut one), Some(vec![new]));
    }

    #[test]
    fn reading_and_writing_nothing_is_no_change() {
        let (mut world, e) = numbers(2);
        world.remove::<usize>(e[1]);
        let mut cursor = ChangeCursor::default();
        read(&world, &mut cursor);
        assert_eq!(world.get::<usize>(e[0]), Some(&0));
        assert_eq!(world.query::<usize>().count(), 1);
        assert!(world.get_mut::<usize>(e[1]).is_none(), "it has none");
        assert_eq!(world.remove::<usize>(e[1]), None);
        world.insert(e[1], "another component");
        assert_eq!(read(&world, &mut cursor), Some(vec![]));
    }

    #[test]
    fn a_pass_over_every_component_says_all_may_have_changed() {
        let (mut world, _) = numbers(2);
        let mut cursor = ChangeCursor::default();
        read(&world, &mut cursor);
        for (_, number) in world.query_mut::<usize>() {
            *number += 1;
        }
        assert_eq!(read(&world, &mut cursor), None);
        assert_eq!(read(&world, &mut cursor), Some(vec![]));
    }

    #[test]
    fn a_reader_left_behind_is_told_so_and_one_that_keeps_up_never_is() {
        let (mut world, e) = numbers(3);
        let (mut slow, mut quick) = (ChangeCursor::default(), ChangeCursor::default());
        read(&world, &mut slow);
        read(&world, &mut quick);
        for turn in 0..4 * SHORTEST {
            let entity = e[turn % 3];
            world.get_mut::<usize>(entity);
            assert_eq!(read(&world, &mut quick), Some(vec![entity]), "turn {turn}");
        }
        assert_eq!(read(&world, &mut slow), None, "older than the log");
        assert_eq!(read(&world, &mut slow), Some(vec![]));
        let numbers = world.components::<usize>().expect("a number");
        let log = numbers.log().0.get().expect("asked for");
        assert!(log.written.len() <= SHORTEST, "{}", log.written.len());
    }

    #[test]
    fn a_cursor_says_nothing_of_another_storage() {
        let (world, _) = numbers(2);
        let (mut other, _) = numbers(2);
        let mut cursor = ChangeCursor::default();
        read(&world, &mut cursor);
        assert_eq!(read(&other, &mut cursor), None, "another world's");
        assert_eq!(read(&other, &mut cursor), Some(vec![]));
        assert_eq!(read(&world, &mut cursor), None, "and back");

        read(&other, &mut cursor);
        other.clear();
        let entity = other.spawn();
        other.insert(entity, 1_usize);
        assert_eq!(read(&other, &mut cursor), None, "made after a clear");

        let numbers = world.components::<usize>().expect("a number");
        read(&world, &mut cursor);
        assert_eq!(numbers.clone().changes(&mut cursor), None, "a copy's");
    }
}
