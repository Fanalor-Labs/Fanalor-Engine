//! A skin's accessors: a primitive's joints and weights, and the skin's
//! inverse bind matrices — each type glTF allows, refused otherwise.

use gltf::accessor::DataType;

use super::read_floats;
use crate::error::GltfError;
use crate::limits::Limits;

/// A skinned primitive's `JOINTS_n`: `VEC4`s of unsigned 8- or 16-bit
/// integers, not normalised (glTF 2.0, "Skinned Mesh Attributes").
pub(crate) fn read_joints(
    accessor: &gltf::Accessor<'_>,
    buffers: &[Vec<u8>],
    limits: &Limits,
) -> Result<Vec<[u16; 4]>, GltfError> {
    let kind = accessor.data_type();
    if !matches!(kind, DataType::U8 | DataType::U16) || accessor.normalized() {
        return Err(GltfError::Accessor {
            accessor: accessor.index(),
            reason: format!(
                "joints must be unsigned bytes or shorts, not normalised; it is {kind:?}{}",
                if accessor.normalized() {
                    ", normalised"
                } else {
                    ""
                }
            ),
        });
    }
    // Small integers are exact as floats.
    Ok(read_floats::<4>(accessor, buffers, limits)?
        .into_iter()
        .map(|j| j.map(|c| c as u16))
        .collect())
}

/// A skinned primitive's `WEIGHTS_n`: `VEC4`s of floats, or of normalised
/// unsigned bytes or shorts read as `0..=1`.
pub(crate) fn read_weights(
    accessor: &gltf::Accessor<'_>,
    buffers: &[Vec<u8>],
    limits: &Limits,
) -> Result<Vec<[f32; 4]>, GltfError> {
    let kind = accessor.data_type();
    let fits = match kind {
        DataType::F32 => true,
        DataType::U8 | DataType::U16 => accessor.normalized(),
        _ => false,
    };
    if !fits {
        return Err(GltfError::Accessor {
            accessor: accessor.index(),
            reason: format!(
                "weights must be floats or normalised unsigned bytes or shorts; it is {kind:?}"
            ),
        });
    }
    read_floats::<4>(accessor, buffers, limits)
}

/// A skin's inverse bind matrices: `MAT4` floats, column-major.
pub(crate) fn read_mat4(
    accessor: &gltf::Accessor<'_>,
    buffers: &[Vec<u8>],
    limits: &Limits,
) -> Result<Vec<[f32; 16]>, GltfError> {
    let kind = accessor.data_type();
    if kind != DataType::F32 {
        return Err(GltfError::Accessor {
            accessor: accessor.index(),
            reason: format!("inverse bind matrices must be floats, not {kind:?}"),
        });
    }
    read_floats::<16>(accessor, buffers, limits)
}
