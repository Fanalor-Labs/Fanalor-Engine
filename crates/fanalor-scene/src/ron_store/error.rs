//! Why a store's file could not be read or written, and the text a save
//! writes.

use std::fmt;

use fanalor_assets::AssetPath;
use serde::Serialize;

/// Why a file could not be read or written.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it outside
/// this crate keeps a `_` arm. One naming every variant does not compile (stage
/// 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_scene::ron_store::RonAssetError as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::Io(..)
///         | E::Parse(..)
///         | E::Serialize(..)
///         | E::Imported(..)
///         | E::Import(..) => 0,
///     }
/// }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum RonAssetError {
    /// The file could not be read or written.
    Io(std::io::Error),
    /// The text is not valid RON for the type.
    Parse(ron::error::SpannedError),
    /// The value could not be turned into RON.
    Serialize(ron::Error),
    /// The path names an asset inside another file — a model's animation
    /// — which is that file's exporter's, never written here.
    Imported(AssetPath),
    /// The importer could not read the asset out of its file: why.
    Import(String),
}

impl fmt::Display for RonAssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "i/o failed: {e}"),
            Self::Parse(e) => write!(f, "not valid RON: {e}"),
            Self::Serialize(e) => write!(f, "could not be written: {e}"),
            Self::Imported(path) => write!(
                f,
                "{} is inside another file, which is its exporter's: it is read, never written",
                path.as_str()
            ),
            Self::Import(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for RonAssetError {}

/// `value` as [`RonStore::write`] puts it in its file: what a save of it
/// would make, for a caller comparing a file with that.
pub fn to_text<T: Serialize>(value: &T) -> Result<String, RonAssetError> {
    ron::ser::to_string_pretty(value, fanalor_assets::pretty_ron())
        .map_err(RonAssetError::Serialize)
}
