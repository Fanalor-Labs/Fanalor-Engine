//! A file's skins: each one's joints and inverse bind matrices, checked.

use gltf::accessor::Dimensions;
use gltf::Document;

use crate::accessor::read_mat4;
use crate::error::GltfError;
use crate::limits::Limits;
use crate::model::{Skin, IDENTITY};

/// Every skin, in the file's order. A skin with no joints, or whose
/// inverse bind matrices are not `MAT4` floats, are fewer than its joints
/// or are not finite, refuses the file: a skinned mesh posed by a wrong
/// matrix is a mesh torn across the screen, not a warning.
pub(super) fn read_all(
    document: &Document,
    buffers: &[Vec<u8>],
    limits: &Limits,
) -> Result<Vec<Skin>, GltfError> {
    document
        .skins()
        .map(|skin| read(&skin, buffers, limits))
        .collect()
}

fn read(skin: &gltf::Skin<'_>, buffers: &[Vec<u8>], limits: &Limits) -> Result<Skin, GltfError> {
    let joints: Vec<usize> = skin.joints().map(|j| j.index()).collect();
    if joints.is_empty() {
        return Err(GltfError::Skin {
            skin: skin.index(),
            reason: "it has no joints".to_owned(),
        });
    }
    let inverse_binds = match skin.inverse_bind_matrices() {
        None => vec![IDENTITY; joints.len()],
        Some(accessor) => {
            if accessor.dimensions() != Dimensions::Mat4 {
                return Err(GltfError::Accessor {
                    accessor: accessor.index(),
                    reason: format!(
                        "inverse bind matrices must be MAT4, not {:?}",
                        accessor.dimensions()
                    ),
                });
            }
            let matrices = read_mat4(&accessor, buffers, limits)?;
            if matrices.len() < joints.len() {
                return Err(GltfError::Skin {
                    skin: skin.index(),
                    reason: format!(
                        "it has {} joints but {} inverse bind matrices",
                        joints.len(),
                        matrices.len()
                    ),
                });
            }
            if let Some(at) = matrices
                .iter()
                .position(|m| m.iter().any(|v| !v.is_finite()))
            {
                return Err(GltfError::Skin {
                    skin: skin.index(),
                    reason: format!("inverse bind matrix {at} is not finite"),
                });
            }
            matrices.into_iter().take(joints.len()).collect()
        }
    };
    Ok(Skin {
        name: skin.name().map(str::to_owned),
        joints,
        skeleton: skin.skeleton().map(|n| n.index()),
        inverse_binds,
    })
}
