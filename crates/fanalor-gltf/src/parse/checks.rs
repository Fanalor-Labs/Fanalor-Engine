//! The checks [`read_document`](super::read_document) makes before the
//! JSON is trusted: the GLB header, the JSON's length, the extensions a
//! file requires, and the counts it states.

use gltf::{Document, Gltf};

use super::READ_EXTENSIONS;
use crate::error::GltfError;
use crate::limits::Limits;

/// The GLB header's declared length, checked before `gltf` reads it:
/// `gltf` subtracts the header's 12 bytes from it unchecked.
pub(super) fn check_glb_header(bytes: &[u8]) -> Result<(), GltfError> {
    if !bytes.starts_with(b"glTF") {
        return Ok(());
    }
    let Some(length) = bytes.get(8..12) else {
        return Err(GltfError::Malformed(
            "the GLB header is cut short".to_owned(),
        ));
    };
    let length = u32::from_le_bytes([length[0], length[1], length[2], length[3]]) as usize;
    if length < 12 || length > bytes.len() {
        return Err(GltfError::Malformed(format!(
            "the GLB header declares {length} bytes; the file holds {}",
            bytes.len()
        )));
    }
    Ok(())
}

/// The JSON's length, capped before `serde` reads it: the whole file for
/// a `.gltf`, the first chunk's declared length for a `.glb` (checked to
/// lie inside the file; `gltf` refuses a first chunk that is not JSON).
pub(super) fn check_json_length(bytes: &[u8], limits: &Limits) -> Result<(), GltfError> {
    let length = if bytes.starts_with(b"glTF") {
        let Some(chunk) = bytes.get(12..16) else {
            return Err(GltfError::Malformed("the GLB has no JSON chunk".to_owned()));
        };
        let length = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as usize;
        if length > bytes.len() - 20.min(bytes.len()) {
            return Err(GltfError::Malformed(format!(
                "the GLB's JSON chunk declares {length} bytes; the file holds {}",
                bytes.len()
            )));
        }
        length
    } else {
        bytes.len()
    };
    if length > limits.json_bytes {
        return Err(GltfError::OverCap {
            what: "the JSON".to_owned(),
            size: length as u64,
            cap: limits.json_bytes as u64,
            unit: "bytes",
        });
    }
    Ok(())
}

/// Refuses a file requiring an extension not in [`READ_EXTENSIONS`],
/// naming each — and what it is commonly called, so "requires Draco"
/// reads as an export setting to untick.
pub(super) fn refuse_required_extensions(gltf: &Gltf) -> Result<(), GltfError> {
    let unread: Vec<String> = gltf
        .extensions_required()
        .filter(|name| !READ_EXTENSIONS.contains(name))
        .map(|name| match common_name(name) {
            Some(common) => format!("{common} ({name})"),
            None => name.to_owned(),
        })
        .collect();
    if unread.is_empty() {
        Ok(())
    } else {
        Err(GltfError::RequiredExtensions(unread))
    }
}

fn common_name(extension: &str) -> Option<&'static str> {
    Some(match extension {
        "KHR_draco_mesh_compression" => "Draco mesh compression",
        "EXT_meshopt_compression" | "KHR_meshopt_compression" => "meshopt compression",
        "KHR_texture_basisu" => "KTX2/BasisU textures",
        "EXT_texture_webp" => "WebP textures",
        "KHR_mesh_quantization" => "quantized vertices",
        _ => return None,
    })
}

/// The counts a file states, capped before anything is read for them.
pub(super) fn check_counts(document: &Document, limits: &Limits) -> Result<(), GltfError> {
    let primitives: usize = document.meshes().map(|m| m.primitives().len()).sum();
    let lights = document.lights().map_or(0, Iterator::count);
    for (what, size, cap) in [
        ("the primitive count", primitives, limits.primitives),
        ("the mesh count", document.meshes().len(), limits.meshes),
        (
            "the accessor count",
            document.accessors().len(),
            limits.accessors,
        ),
        (
            "the buffer view count",
            document.views().len(),
            limits.buffer_views,
        ),
        ("the buffer count", document.buffers().len(), limits.buffers),
        ("the node count", document.nodes().len(), limits.nodes),
        ("the image count", document.images().len(), limits.images),
        (
            "the texture count",
            document.textures().len(),
            limits.textures,
        ),
        (
            "the material count",
            document.materials().len(),
            limits.materials,
        ),
        ("the camera count", document.cameras().len(), limits.cameras),
        ("the light count", lights, limits.lights),
        (
            "the animation count",
            document.animations().len(),
            limits.animations,
        ),
    ] {
        if size > cap {
            return Err(GltfError::OverCap {
                what: what.to_owned(),
                size: size as u64,
                cap: cap as u64,
                unit: "items",
            });
        }
    }
    Ok(())
}
