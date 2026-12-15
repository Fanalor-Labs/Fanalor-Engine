//! A file's [`Outline`]: its JSON read and checked as [`parse`](super::parse)
//! checks it, and its buffers left alone — for a `.glb`, without reading
//! past its JSON chunk ([`glb_json_range`]).

use std::ops::Range;

use gltf::accessor::{DataType, Dimensions};
use gltf::mesh::Mode;
use gltf::Semantic;

use super::{read_document, scene, Opened};
use crate::error::GltfError;
use crate::limits::Limits;
use crate::model::{MeshOutline, Outline, PrimitiveOutline};
use crate::warnings::Warnings;

/// Reads how a `.gltf` or `.glb` is put together without reading its
/// buffers: refused for every reason [`parse`](super::parse) refuses a
/// file before it reads a buffer — the caps on the file, the JSON and the
/// counts, an unread required extension, a malformed or invalid document,
/// a node tree that is not a forest.
///
/// A file this accepts may still be refused by `parse` (a buffer missing,
/// an accessor past its view): its outline is what a scene spawns, and its
/// parts then draw as the missing mesh does. What `parse` warns about is
/// not said here; `parse` says it once.
///
/// `bytes` may be a whole file or, for a `.glb`, its JSON chunk alone
/// ([`glb_json_range`]): the outline reads nothing else.
pub fn outline(bytes: &[u8], limits: &Limits) -> Result<Outline, GltfError> {
    let Opened { document, .. } = read_document(bytes, limits)?;
    of(&document, limits)
}

/// The outline of a document already read and checked.
pub(super) fn of(document: &gltf::Document, limits: &Limits) -> Result<Outline, GltfError> {
    let meshes = document
        .meshes()
        .map(|mesh| MeshOutline {
            name: mesh.name().map(str::to_owned),
            primitives: mesh
                .primitives()
                .filter(|p| {
                    matches!(
                        p.mode(),
                        Mode::Triangles | Mode::TriangleStrip | Mode::TriangleFan
                    ) && p.get(&Semantic::Positions).is_none_or(|a| a.count() > 0)
                })
                .map(|p| PrimitiveOutline {
                    index: p.index(),
                    material: p.material().index(),
                    bounds: p.get(&Semantic::Positions).and_then(|a| bounds(&a)),
                })
                .collect(),
        })
        .collect();
    let materials = document
        .materials()
        .map(|m| m.name().map(str::to_owned))
        .collect();
    let (nodes, roots) = scene::read_nodes(document, limits, &mut Warnings::default())?;
    Ok(Outline {
        meshes,
        materials,
        nodes,
        roots,
        cameras: scene::read_cameras(document),
        lights: scene::read_lights(document),
        animations: document
            .animations()
            .map(|a| a.name().map(str::to_owned))
            .collect(),
    })
}

/// The box a `POSITION` accessor declares, as the floats a whole read
/// turns its elements into: an integer
/// one's `min` and `max` are in its own units, so a normalized one's are
/// scaled as its elements are. `None` unless both are three finite numbers
/// with the least no greater than the greatest.
fn bounds(accessor: &gltf::Accessor<'_>) -> Option<[[f32; 3]; 2]> {
    if accessor.dimensions() != Dimensions::Vec3 {
        return None;
    }
    let (kind, normalized) = (accessor.data_type(), accessor.normalized());
    let corner = |value: Option<gltf::json::Value>| -> Option<[f32; 3]> {
        let value = value?;
        let numbers = value.as_array()?;
        if numbers.len() != 3 {
            return None;
        }
        let mut corner = [0.0; 3];
        for (slot, number) in corner.iter_mut().zip(numbers) {
            *slot = as_float(number.as_f64()?, kind, normalized);
            if !slot.is_finite() {
                return None;
            }
        }
        Some(corner)
    };
    let (min, max) = (corner(accessor.min())?, corner(accessor.max())?);
    (0..3).all(|k| min[k] <= max[k]).then_some([min, max])
}

/// A component's declared value as the float its element is read as.
fn as_float(value: f64, kind: DataType, normalized: bool) -> f32 {
    if !normalized {
        return value as f32;
    }
    let scaled = match kind {
        DataType::F32 => value,
        DataType::U8 => value / f64::from(u8::MAX),
        DataType::U16 => value / f64::from(u16::MAX),
        DataType::U32 => value / f64::from(u32::MAX),
        DataType::I8 => (value / f64::from(i8::MAX)).max(-1.0),
        DataType::I16 => (value / f64::from(i16::MAX)).max(-1.0),
    };
    scaled as f32
}

/// The bytes needed to read a GLB header and its JSON chunk's header.
pub const GLB_HEAD_BYTES: usize = 20;

/// Where a `.glb`'s JSON chunk lies in the file, from the file's first
/// [`GLB_HEAD_BYTES`] (or fewer, when the file is shorter): `None` when
/// the file is not a GLB (a `.gltf` is all JSON). Refused for a header
/// declaring a file over [`Limits::file_bytes`] or a JSON chunk over
/// [`Limits::json_bytes`], a first chunk that is not JSON, or a header cut
/// short — so a reader of the outline reads at most `json_bytes` of a
/// file of any size.
pub fn glb_json_range(head: &[u8], limits: &Limits) -> Result<Option<Range<usize>>, GltfError> {
    if !head.starts_with(b"glTF") {
        return Ok(None);
    }
    let word = |at: usize| {
        head.get(at..at + 4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) as usize)
            .ok_or_else(|| GltfError::Malformed("the GLB header is cut short".to_owned()))
    };
    let total = word(8)?;
    if total > limits.file_bytes {
        return Err(GltfError::OverCap {
            what: "the file".to_owned(),
            size: total as u64,
            cap: limits.file_bytes as u64,
            unit: "bytes",
        });
    }
    let length = word(12)?;
    if head.get(16..20) != Some(b"JSON".as_slice()) {
        return Err(GltfError::Malformed(
            "the GLB's first chunk is not its JSON".to_owned(),
        ));
    }
    if length > limits.json_bytes {
        return Err(GltfError::OverCap {
            what: "the JSON".to_owned(),
            size: length as u64,
            cap: limits.json_bytes as u64,
            unit: "bytes",
        });
    }
    if GLB_HEAD_BYTES + length > total {
        return Err(GltfError::Malformed(format!(
            "the GLB's JSON chunk declares {length} bytes; the header, {total} in all"
        )));
    }
    Ok(Some(GLB_HEAD_BYTES..GLB_HEAD_BYTES + length))
}
