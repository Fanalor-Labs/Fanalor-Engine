//! The files a glTF document names beside itself — its buffers' and its
//! images' relative URIs — read from its JSON, with no buffer fetched.

use gltf::buffer::Source as BufferSource;
use gltf::image::Source as ImageSource;

use super::{read_document, Opened};
use crate::error::GltfError;
use crate::limits::Limits;
use crate::uri::{classify, Uri};

/// Every relative URI `bytes` names — each buffer's, then each image's, in
/// the file's order, each once — percent-decoded and `/`-separated, as
/// [`parse`](super::parse) would fetch them: what a tool watching a model
/// or hashing what it reads follows. `data:` URIs and a `.glb`'s own
/// binary chunk name no file; a URI [`parse`](super::parse) would refuse
/// (another scheme, an absolute path) is left out, as nothing reads it.
///
/// Refused as [`outline`](super::outline) refuses a document: `bytes` may
/// be a whole file or, for a `.glb`, its JSON chunk alone.
pub fn files(bytes: &[u8], limits: &Limits) -> Result<Vec<String>, GltfError> {
    let Opened { document, .. } = read_document(bytes, limits)?;
    let buffers = document
        .buffers()
        .filter_map(|buffer| match buffer.source() {
            BufferSource::Uri(uri) => Some(uri),
            BufferSource::Bin => None,
        });
    let images = document.images().filter_map(|image| match image.source() {
        ImageSource::Uri { uri, .. } => Some(uri),
        ImageSource::View { .. } => None,
    });
    let mut out: Vec<String> = Vec::new();
    for uri in buffers.chain(images) {
        // A `data:` URI is not decoded only to be dropped: it can be
        // megabytes.
        if uri
            .get(..5)
            .is_some_and(|s| s.eq_ignore_ascii_case("data:"))
        {
            continue;
        }
        if let Ok(Uri::Relative(path)) = classify(uri) {
            if !out.contains(&path) {
                out.push(path);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffers_then_images_each_once_and_no_data_uri() {
        let json = br#"{
            "asset": {"version": "2.0"},
            "buffers": [
                {"uri": "mesh.bin", "byteLength": 4},
                {"uri": "data:application/octet-stream;base64,AAAAAA==", "byteLength": 4},
                {"uri": "mesh.bin", "byteLength": 4}
            ],
            "images": [
                {"uri": "tex/brick%20red.png"},
                {"uri": "https://example.com/x.png"},
                {"uri": "data:image/png;base64,AAAA"}
            ]
        }"#;
        let named = files(json, &Limits::DEFAULT).expect("a valid document");
        assert_eq!(named, ["mesh.bin", "tex/brick red.png"]);
    }
}
