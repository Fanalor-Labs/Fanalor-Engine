//! 3D meshes under handles: the built-in primitives, the primitives of
//! the models [`Models`](crate::Models) loaded, and a magenta cube for a
//! mesh that will not load.
//!
//! Kept on the CPU and uploaded to the GPU by [`Meshes::upload`], so a 2D
//! game that never draws 3D uploads nothing, and culling reads a mesh's
//! bounds without a device. A model's primitive is a [`MeshPath::File`]
//! naming its sub-asset (`models/crate.glb#Mesh0/Primitive0`); one no
//! loaded model provides draws the magenta cube and is warned about once.

pub mod builtin;
pub mod mesh_path;
pub mod snapshot;

use std::collections::HashSet;
use std::sync::Arc;

use fanalor_render::render3d::{Aabb3, Mesh3D, MeshData3D, MeshDataError, SkinBounds3D};
use fanalor_render::wgpu;

pub use builtin::BuiltinMesh;
pub use mesh_path::{MeshPath, MeshPathError, BUILTIN_PREFIX};
pub use snapshot::MeshSnapshot;

use crate::handle::Handle;
use crate::path::AssetPath;
use crate::store::Assets;

/// The tint a mesh that will not load is drawn in, linear: the asset rule
/// "a bad name draws magenta", as a texture's does.
pub const MISSING_TINT: [f32; 4] = [1.0, 0.0, 1.0, 1.0];

/// What [`Meshes::resolve`] answers: the mesh to draw, and whether it is
/// the stand-in for one that will not load (draw it [`MISSING_TINT`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedMesh {
    /// The mesh to draw.
    pub handle: Handle<Mesh3D>,
    /// Whether it stands in for a mesh that will not load.
    pub missing: bool,
}

/// One stored mesh: its triangles, its bounds (and, skinned, each joint's
/// share of them), and its GPU buffers once uploaded.
#[derive(Debug)]
struct Entry {
    data: Arc<MeshData3D>,
    bounds: Aabb3,
    skin: Option<SkinBounds3D>,
    gpu: Option<Mesh3D>,
    label: String,
    /// Which triangles these are: see [`Meshes::revision_of`].
    revision: u64,
}

/// Meshes by handle: every [`BuiltinMesh`], made once.
#[derive(Debug)]
pub struct Meshes {
    store: Assets<Entry>,
    /// Each built-in mesh's handle, in [`BuiltinMesh::ALL`]'s order.
    builtins: [Handle<Entry>; BuiltinMesh::ALL.len()],
    /// Every mesh by its path: the built-in ones, and the primitives models
    /// provided by their sub-asset path.
    named: MeshSnapshot,
    /// Paths already warned about, so a missing mesh is said once.
    warned: HashSet<AssetPath>,
    /// The revision the next stored triangles get.
    next_revision: u64,
}

impl Default for Meshes {
    fn default() -> Self {
        Self::new()
    }
}

impl Meshes {
    /// A store holding every built-in mesh, on the CPU.
    pub fn new() -> Self {
        let mut store = Assets::new();
        let mut named = MeshSnapshot::default();
        let builtins = BuiltinMesh::ALL.map(|mesh| {
            let data = Arc::new(mesh.generate());
            let bounds = data.bounds().expect("a built-in mesh has vertices");
            let label = format!("{BUILTIN_PREFIX}{}", mesh.name());
            let handle = store.insert(Entry {
                data: Arc::clone(&data),
                bounds,
                skin: None,
                gpu: None,
                label,
                revision: 0,
            });
            named.put(MeshPath::Builtin(mesh), data, 0, handle);
            handle
        });
        Self {
            store,
            builtins,
            named,
            warned: HashSet::new(),
            next_revision: 1,
        }
    }

    /// Stores `data` as the mesh `path` names — a model's primitive, by
    /// its sub-asset path — and returns its handle. A path already stored
    /// keeps its handle and takes the new triangles (hot reload: every
    /// instance drawing it draws the new ones, re-uploaded next frame).
    /// Triangles that cannot be drawn are refused and nothing changes.
    pub fn insert_file(
        &mut self,
        path: &AssetPath,
        data: MeshData3D,
    ) -> Result<Handle<Mesh3D>, MeshDataError> {
        data.check()?;
        let bounds = data.bounds().ok_or(MeshDataError::Empty)?;
        let skin = data.skin_bounds();
        let data = Arc::new(data);
        let revision = self.next_revision;
        self.next_revision += 1;
        let name = MeshPath::File(path.clone());
        if let Some(handle) = self.named.handle_of(&name) {
            if let Some(entry) = self.store.get_mut(handle) {
                self.named.put(name, Arc::clone(&data), revision, handle);
                entry.data = data;
                entry.bounds = bounds;
                entry.skin = skin;
                entry.gpu = None;
                entry.revision = revision;
                return Ok(typed(handle));
            }
        }
        let handle = self.store.insert(Entry {
            data: Arc::clone(&data),
            bounds,
            skin,
            gpu: None,
            label: path.as_str().to_owned(),
            revision,
        });
        self.named.put(name, data, revision, handle);
        Ok(typed(handle))
    }

    /// How many meshes are stored, the built-in ones included.
    pub fn len(&self) -> usize {
        self.store.len()
    }

    /// Whether no mesh is stored: never, as the built-in ones always are.
    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }

    /// Forgets the mesh `path` names — a primitive its model no longer
    /// has: an instance naming it draws the magenta cube from then on.
    /// Whether there was one.
    pub fn remove_file(&mut self, path: &AssetPath) -> bool {
        let Some(handle) = self.named.take(&MeshPath::File(path.clone())) else {
            return false;
        };
        self.store.remove(handle);
        self.warned.remove(path);
        true
    }

    /// The mesh `path` names, or the magenta stand-in — warned about the
    /// first time a path is asked for.
    pub fn resolve(&mut self, path: &MeshPath) -> ResolvedMesh {
        match path {
            MeshPath::Builtin(mesh) => ResolvedMesh {
                handle: self.builtin(*mesh),
                missing: false,
            },
            MeshPath::File(file) => {
                if let Some(handle) = self.named.handle_of(path) {
                    return ResolvedMesh {
                        handle: typed(handle),
                        missing: false,
                    };
                }
                // Looked up before inserting: asked every frame, a clone of
                // the path each time would be an allocation per instance.
                if !self.warned.contains(file) {
                    self.warned.insert(file.clone());
                    log::warn!(
                        "mesh {} is no loaded model's primitive (name one as \
                         `models/crate.glb#Mesh0/Primitive0`); drawing a magenta cube",
                        file.as_str()
                    );
                }
                ResolvedMesh {
                    handle: self.builtin(BuiltinMesh::Cube),
                    missing: true,
                }
            }
        }
    }

    /// The bounds of the mesh `path` names about its origin, when it is
    /// loaded: a built-in's own, a model's primitive's as it was stored
    /// ([`insert_file`](Self::insert_file)); `None` for a file not stored
    /// (yet, or at all), so a caller falls back to the box of the magenta
    /// cube it is drawn as. Reads only: nothing is loaded or warned about.
    pub fn bounds_of(&self, path: &MeshPath) -> Option<Aabb3> {
        self.bounds(typed(self.named.handle_of(path)?))
    }

    /// The triangles of the mesh `path` names, when they are stored: a
    /// built-in's, a loaded model's primitive's. Reads only.
    pub fn data_of(&self, path: &MeshPath) -> Option<&MeshData3D> {
        self.named.data_of(path)
    }

    /// Which triangles the mesh `path` names holds now, when stored: a
    /// number that changes whenever they are replaced (a model's
    /// re-import) or stored again after being let go, and never comes
    /// back. What a cache of something built from a mesh — a collider's
    /// geometry — is keyed by, so a hot reload rebuilds it.
    pub fn revision_of(&self, path: &MeshPath) -> Option<u64> {
        self.named.revision_of(path)
    }

    /// Every mesh stored now, by path, for a reader that keeps them while
    /// this store is out of its reach: the 3D physics, whose queries build
    /// a mesh collider's geometry in the middle of a game's tick. It stays
    /// as it is when a mesh is stored or removed after, and
    /// [`MeshSnapshot::is`] says whether one was.
    pub fn snapshot(&self) -> &MeshSnapshot {
        &self.named
    }

    /// The handle of a built-in mesh.
    pub fn builtin(&self, mesh: BuiltinMesh) -> Handle<Mesh3D> {
        typed(self.builtins[mesh as usize])
    }

    /// The box around `handle`'s mesh in its own space, if it is current.
    pub fn bounds(&self, handle: Handle<Mesh3D>) -> Option<Aabb3> {
        self.entry(handle).map(|entry| entry.bounds)
    }

    /// Each joint's box around the vertices it holds, in the bind pose,
    /// when `handle` is current and skinned: what a posed instance's
    /// bounds are made from
    /// ([`SkinBounds3D::posed`](fanalor_render::render3d::SkinBounds3D::posed)).
    pub fn skin_bounds(&self, handle: Handle<Mesh3D>) -> Option<&SkinBounds3D> {
        self.entry(handle).and_then(|entry| entry.skin.as_ref())
    }

    /// `handle`'s triangles, if it is current.
    pub fn data(&self, handle: Handle<Mesh3D>) -> Option<&MeshData3D> {
        self.entry(handle).map(|entry| &*entry.data)
    }

    /// Uploads every mesh not on the GPU yet. Cheap when all are.
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        for handle in self.named.handles() {
            let Some(entry) = self.store.get_mut(handle) else {
                continue;
            };
            if entry.gpu.is_some() {
                continue;
            }
            match Mesh3D::new(device, queue, &entry.label, &entry.data) {
                Ok(mesh) => entry.gpu = Some(mesh),
                Err(e) => log::error!("mesh {} cannot be drawn: {e}", entry.label),
            }
        }
    }

    /// Lets go of every mesh's GPU buffers, keeping its triangles and its
    /// handle: the next [`upload`](Self::upload) makes them again — on a new
    /// device, after the old one was lost. Answers how many were on the GPU.
    pub fn forget_gpu(&mut self) -> usize {
        let mut forgotten = 0;
        for handle in self.named.handles() {
            if let Some(entry) = self.store.get_mut(handle) {
                forgotten += usize::from(entry.gpu.take().is_some());
            }
        }
        forgotten
    }

    /// `handle`'s GPU buffers, once [`upload`](Self::upload)ed.
    pub fn gpu(&self, handle: Handle<Mesh3D>) -> Option<&Mesh3D> {
        self.entry(handle).and_then(|entry| entry.gpu.as_ref())
    }

    fn entry(&self, handle: Handle<Mesh3D>) -> Option<&Entry> {
        self.store
            .get(Handle::new(handle.index(), handle.generation()))
    }
}

/// The public handle of a stored entry: the same slot, typed by what it
/// draws as.
fn typed(handle: Handle<Entry>) -> Handle<Mesh3D> {
    Handle::new(handle.index(), handle.generation())
}

#[cfg(test)]
mod tests;
