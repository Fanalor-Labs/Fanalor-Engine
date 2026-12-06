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
/// The same value inserted on `entity`, never encoded again: a wire form
/// that rounds (a rotation's smallest three) rounds once, not twice.
type LerpApplyFn = fn(&mut World, Entity, &[u8], &[u8], f32) -> Result<(), postcard::Error>;

/// What the registry keeps for a replicated type.
#[derive(Clone, Copy)]
pub(in crate::format::registry) struct ReplicateFns {
    pub(super) encode: EncodeFn,
    pub(super) apply: ApplyFn,
    pub(super) present: PresentFn,
    pub(super) lerp: Option<(LerpFn, LerpApplyFn)>,
}

impl ReplicateFns {
    /// `T` as plain postcard.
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

    /// `T` as plain postcard, interpolated.
    pub(super) fn interpolated<T: Serialize + DeserializeOwned + Interpolate + 'static>() -> Self {
        Self {
            lerp: Some((
                |from, to, t| {
                    let from: T = decode(from)?;
                    let to: T = decode(to)?;
                    postcard::to_allocvec(&from.interpolate(&to, t))
                },
                |world, entity, from, to, t| {
                    let from: T = decode(from)?;
                    let to: T = decode(to)?;
                    world.insert(entity, from.interpolate(&to, t));
                    Ok(())
                },
            )),
            ..Self::of::<T>()
        }
    }

    /// `T` travelling as its wire form `W`.
    pub(super) fn as_wire<T, W>() -> Self
    where
        T: From<W> + 'static,
        W: Serialize + DeserializeOwned + for<'a> From<&'a T>,
    {
        Self {
            encode: |world, entity| {
                world
                    .get::<T>(entity)
                    .map(|value| postcard::to_allocvec(&W::from(value)))
            },
            present: |world| world.component_count::<T>() > 0,
            apply: |world, entity, bytes| {
                let wire: W = decode(bytes)?;
                world.insert(entity, T::from(wire));
                Ok(())
            },
            lerp: None,
        }
    }

    /// `T` travelling as `W`, interpolated as `T`: each end decoded, the
    /// value between them made, and encoded again only for
    /// [`ComponentRegistry::lerp_replicated`](super::ComponentRegistry::lerp_replicated).
    pub(super) fn interpolated_as<T, W>() -> Self
    where
        T: From<W> + Interpolate + 'static,
        W: Serialize + DeserializeOwned + for<'a> From<&'a T>,
    {
        Self {
            lerp: Some((
                |from, to, t| {
                    let from = T::from(decode::<W>(from)?);
                    let to = T::from(decode::<W>(to)?);
                    postcard::to_allocvec(&W::from(&from.interpolate(&to, t)))
                },
                |world, entity, from, to, t| {
                    let from = T::from(decode::<W>(from)?);
                    let to = T::from(decode::<W>(to)?);
                    world.insert(entity, from.interpolate(&to, t));
                    Ok(())
                },
            )),
            ..Self::as_wire::<T, W>()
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
