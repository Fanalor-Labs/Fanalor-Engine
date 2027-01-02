//! A 3D mesh on the GPU.

use std::sync::atomic::{AtomicU64, Ordering};

use super::bounds::Aabb3;
use super::mesh_data::{MeshData3D, MeshDataError};
use super::skin::SkinVertex3D;

/// What each mesh is told apart by: a shadow drawn of one is not another's.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// A mesh's vertex and `u32` index buffers, and its local bounds for
/// culling — and a skinned mesh's [`SkinVertex3D`] stream. Made once per
/// mesh and drawn by every instance of it.
#[derive(Debug)]
pub struct Mesh3D {
    id: u64,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    bounds: Aabb3,
    skin: Option<wgpu::Buffer>,
}

impl Mesh3D {
    /// Uploads `data`, refused when it cannot be drawn
    /// ([`MeshData3D::check`]).
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        data: &MeshData3D,
    ) -> Result<Self, MeshDataError> {
        data.check()?;
        let bounds = data.bounds().ok_or(MeshDataError::Empty)?;
        let index_count =
            u32::try_from(data.indices.len()).map_err(|_| MeshDataError::IndexOutOfRange {
                index: u32::MAX,
                vertices: data.vertices.len(),
            })?;
        let vertices = crate::upload_buffer(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(&data.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            },
        );
        let indices = crate::upload_buffer(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(&data.indices),
                usage: wgpu::BufferUsages::INDEX,
            },
        );
        // As the GPU blends it: a joint past a palette gives no weight.
        let skin = data.is_skinned().then(|| {
            let sanitized: Vec<SkinVertex3D> = data.skin.iter().map(|s| s.sanitized()).collect();
            crate::upload_buffer(
                device,
                queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: bytemuck::cast_slice(&sanitized),
                    usage: wgpu::BufferUsages::VERTEX,
                },
            )
        });
        Ok(Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            vertices,
            indices,
            index_count,
            bounds,
            skin,
        })
    }

    /// What tells it from every other mesh uploaded this session, one
    /// loaded again in its place included: its buffers never change.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The skin stream, of [`SkinVertex3D`]s, for a skinned mesh.
    pub fn skin(&self) -> Option<&wgpu::Buffer> {
        self.skin.as_ref()
    }

    /// The vertex buffer, of [`Vertex3D`](super::Vertex3D)s.
    pub fn vertices(&self) -> &wgpu::Buffer {
        &self.vertices
    }

    /// The index buffer, `u32`s.
    pub fn indices(&self) -> &wgpu::Buffer {
        &self.indices
    }

    /// How many indices it draws: three per triangle.
    pub fn index_count(&self) -> u32 {
        self.index_count
    }

    /// The box around it in its own space, at bind for a skinned mesh
    /// ([`SkinBounds3D::posed`](super::SkinBounds3D::posed) poses it).
    pub fn bounds(&self) -> Aabb3 {
        self.bounds
    }
}
