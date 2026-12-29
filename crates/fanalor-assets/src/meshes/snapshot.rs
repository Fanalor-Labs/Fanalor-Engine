//! The stored meshes by name, as they are at one moment, for a reader the
//! store cannot be lent to.
//!
//! The store ([`Meshes`](super::Meshes)) belongs to what draws. A 3D query
//! is asked with the world and the physics alone, from the middle of a
//! game's tick, and may meet a collider whose mesh nothing has built: the
//! physics keeps one of these for it. Taking one copies no triangle, and
//! [`MeshSnapshot::is`] says whether anything was stored or let go since
//! without looking at a single mesh.

use std::collections::HashMap;
use std::sync::Arc;

use fanalor_render::render3d::MeshData3D;

use super::{Entry, MeshPath};
use crate::handle::Handle;

/// Every mesh a [`Meshes`](super::Meshes) held when it was asked for one,
/// by the path that names it. The triangles are shared, not copied.
#[derive(Debug, Clone, Default)]
pub struct MeshSnapshot(Arc<HashMap<MeshPath, Stored>>);

/// One mesh of a snapshot.
#[derive(Debug, Clone)]
struct Stored {
    data: Arc<MeshData3D>,
    revision: u64,
    /// The store's own entry for it.
    handle: Handle<Entry>,
}

impl MeshSnapshot {
    /// The triangles of the mesh `path` names, if it was stored: a
    /// built-in's, a loaded model's primitive's.
    pub fn data_of(&self, path: &MeshPath) -> Option<&MeshData3D> {
        self.0.get(path).map(|stored| &*stored.data)
    }

    /// Which triangles those are:
    /// [`Meshes::revision_of`](super::Meshes::revision_of).
    pub fn revision_of(&self, path: &MeshPath) -> Option<u64> {
        self.0.get(path).map(|stored| stored.revision)
    }

    /// Whether `other` is this one: of the same store, with nothing stored,
    /// replaced or removed between the two.
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// The store's entry for the mesh `path` names.
    pub(super) fn handle_of(&self, path: &MeshPath) -> Option<Handle<Entry>> {
        self.0.get(path).map(|stored| stored.handle)
    }

    /// Every mesh's entry in the store, in no order.
    pub(super) fn handles(&self) -> impl Iterator<Item = Handle<Entry>> + '_ {
        self.0.values().map(|stored| stored.handle)
    }

    /// Notes the mesh now stored under `path`. The map is copied first when
    /// someone holds this snapshot, which stays as it was taken.
    pub(super) fn put(
        &mut self,
        path: MeshPath,
        data: Arc<MeshData3D>,
        revision: u64,
        handle: Handle<Entry>,
    ) {
        let stored = Stored {
            data,
            revision,
            handle,
        };
        Arc::make_mut(&mut self.0).insert(path, stored);
    }

    /// Forgets the mesh `path` names, and answers its entry.
    pub(super) fn take(&mut self, path: &MeshPath) -> Option<Handle<Entry>> {
        self.0.get(path)?;
        let stored = Arc::make_mut(&mut self.0).remove(path)?;
        Some(stored.handle)
    }
}
