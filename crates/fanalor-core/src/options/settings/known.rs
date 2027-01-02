//! A field of the options file whose value this build may not know: a later
//! version's word, or one typed wrong in a file edited by hand.

use ron::value::RawValue;
use serde::de::{Deserialize, DeserializeOwned, Deserializer};

/// Reads the field, or its default when its value is not a `T`, which is
/// said: one word not known is no reason to lose the player's other choices,
/// and the next save would write that loss.
///
/// Read as text first, since RON cannot pass over an enum's variant once it
/// has started to read it. A value that is not RON fails the file.
pub(super) fn or_default<'de, D, T>(field: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    let text = Box::<RawValue>::deserialize(field)?;
    Ok(text.into_rust().unwrap_or_else(|e| {
        log::warn!(
            "the options file's {:?} does not read in this build, and is taken as not \
             there: {}",
            text.get_ron().trim(),
            e.code
        );
        T::default()
    }))
}
