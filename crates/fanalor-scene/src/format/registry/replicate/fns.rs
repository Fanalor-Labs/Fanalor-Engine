//! The functions the registry keeps for a replicated type: its value
//! encoded, applied, present, and interpolated between two encodings.

use fanalor_ecs::{Entity, World};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::interpolate::Interpolate;

/// The value on `entity`, encoded; `None` when it has none.
type EncodeFn = fn(&World, Entity) -> Option<Result<Vec<u8>, postcard::Error>>;
/// An encoded value inserted on `entity`, replacing any there.
type ApplyFn = fn(&mut World, Entity, &[u8]) -> Result<(), postcard::Error>;
/// Whether any entity of the world has one.
type PresentFn = fn(&World) -> bool;
/// The value a fraction `t` of the way from one encoded value to another.
type LerpFn = fn(&[u8], &[u8], f32) -> Result<Vec<u8>, postcard::Error>;

/// What the registry keeps for a replicated type.
#[derive(Clone, Copy)]
pub(in crate::format::registry) struct ReplicateFns {
    pub(super) encode: EncodeFn,
    pub(super) apply: ApplyFn,
    pub(super) present: PresentFn,
    pub(super) lerp: Option<LerpFn>,
}

impl ReplicateFns {
    pub(super) fn of<T: Serialize + DeserializeOwned + 'static>() -> Self {
        Self {
            encode: |world, entity| world.get::<T>(entity).map(postcard::to_allocvec),
            present: |world| world.component_count::<T>() > 0,
            apply: |world, entity, bytes| {
                let value: T = decode(bytes)?;
                world.insert(entity, value);
                Ok(())
            },
            lerp: None,
        }
    }

    pub(super) fn interpolated<T: Serialize + DeserializeOwned + Interpolate + 'static>() -> Self {
        Self {
            lerp: Some(|from, to, t| {
                let from: T = decode(from)?;
                let to: T = decode(to)?;
                postcard::to_allocvec(&from.interpolate(&to, t))
            }),
            ..Self::of::<T>()
        }
    }
}

/// One value, and nothing after it: bytes from the network are untrusted,
/// and trailing ones mean the sender and we disagree about the type.
pub(super) fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, postcard::Error> {
    let (value, rest) = postcard::take_from_bytes(bytes)?;
    if rest.is_empty() {
        Ok(value)
    } else {
        Err(postcard::Error::DeserializeBadEncoding)
    }
}
