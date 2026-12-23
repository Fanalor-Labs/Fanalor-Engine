//! Which registered types the server sends its clients, and the compact
//! encoding they travel in.
//!
//! A scene file stores a component as RON — readable, merged in git, and
//! about three times the size of the value. On the wire the same value is
//! `postcard`: varints and raw floats, no field names, so a `Transform2D` is
//! 20 bytes. Both conversions are captured at registration, as the RON ones
//! are, so replication walks the registry and never names a type.

use fanalor_ecs::{Entity, World};
use serde::de::DeserializeOwned;
use serde::Serialize;

use super::registration::Registration;
use super::ComponentRegistry;
use crate::interpolate::Interpolate;

mod error;
mod fns;

pub use error::ReplicateError;
#[cfg(test)]
use fns::decode;
pub(super) use fns::ReplicateFns;

/// A replicated type, as [`ComponentRegistry::replicated`] lists it: the
/// handle every replication call takes.
///
/// Cheap to copy and valid for the registry it came from; an index into
/// another registry is a wrong answer, not a crash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReplicatedComponent {
    entry: usize,
    /// The name a scene file stores it under — what the server and its
    /// clients agree on, rather than an index each counts on its own.
    pub name: &'static str,
    /// Whether remote copies are drawn between snapshots rather than snapped
    /// to each: registered with
    /// [`replicate_interpolated`](ComponentRegistry::replicate_interpolated).
    pub interpolated: bool,
}

impl<T> Registration<'_, T>
where
    T: Serialize + DeserializeOwned + 'static,
{
    /// The server sends it to its clients (see
    /// [`ComponentRegistry::replicate`]).
    pub fn replicated(mut self) -> Self {
        self.set_replicate(ReplicateFns::of::<T>());
        self
    }

    /// The server sends it, and remote copies are drawn between snapshots
    /// (see [`ComponentRegistry::replicate_interpolated`]).
    pub fn replicated_interpolated(mut self) -> Self
    where
        T: Interpolate,
    {
        self.set_replicate(ReplicateFns::interpolated::<T>());
        self
    }

    /// The server sends it as its wire form `W` (see
    /// [`ComponentRegistry::replicate_as`]).
    pub fn replicated_as<W>(mut self) -> Self
    where
        T: From<W>,
        W: Serialize + DeserializeOwned + for<'a> From<&'a T>,
    {
        self.set_replicate(ReplicateFns::as_wire::<T, W>());
        self
    }

    /// The server sends it as `W`, and remote copies are drawn between
    /// snapshots (see [`ComponentRegistry::replicate_interpolated_as`]).
    pub fn replicated_interpolated_as<W>(mut self) -> Self
    where
        T: From<W> + Interpolate,
        W: Serialize + DeserializeOwned + for<'a> From<&'a T>,
    {
        self.set_replicate(ReplicateFns::interpolated_as::<T, W>());
        self
    }
}

impl ComponentRegistry {
    /// Marks the registered type `T` as replicated: on an entity carrying
    /// [`Replicated`](crate::Replicated), the server sends its value to
    /// every client when it changes. `Transform2D` and `Transform3D` are by
    /// default, both interpolated.
    ///
    /// Opt-in per type, as Unreal's `UPROPERTY(Replicated)` and Bevy
    /// replicon's `replicate::<C>()` are: most components (a sprite's
    /// texture, a collider's shape) never change in play and are made on
    /// each end from the same prefab.
    pub fn replicate<T>(&mut self) -> Result<(), ReplicateError>
    where
        T: Serialize + DeserializeOwned + 'static,
    {
        self.set_replicate::<T>(ReplicateFns::of::<T>())
    }

    /// [`replicate`](Self::replicate), and remote copies are drawn between
    /// the two snapshots around the client's render time rather than
    /// snapped to the newest.
    pub fn replicate_interpolated<T>(&mut self) -> Result<(), ReplicateError>
    where
        T: Serialize + DeserializeOwned + Interpolate + 'static,
    {
        self.set_replicate::<T>(ReplicateFns::interpolated::<T>())
    }

    /// [`replicate`](Self::replicate), sent as the wire form `W` rather
    /// than as `T` itself — Bevy replicon's `replicate_as::<C, T>()`,
    /// Unreal's `NetSerialize`: a type whose file form is not its best
    /// wire form (`Transform3D`, whose rotation travels as six bytes,
    /// [`Transform3DWire`](crate::Transform3DWire)) says how it travels
    /// once, here, and every snapshot, delta, interpolation and prediction
    /// correction carries `W`'s bytes. The delta compares those bytes, so a
    /// `W` that encodes one value one way (canonical) is resent only when
    /// it changes.
    ///
    /// The scene's file form is unchanged: `W` is only what travels. A wire
    /// form changes what a session sends, so registering one is a
    /// `REPLICATION_WIRE_VERSION` bump in the engine and a protocol change
    /// in a game.
    pub fn replicate_as<T, W>(&mut self) -> Result<(), ReplicateError>
    where
        T: From<W> + 'static,
        W: Serialize + DeserializeOwned + for<'a> From<&'a T>,
    {
        self.set_replicate::<T>(ReplicateFns::as_wire::<T, W>())
    }

    /// [`replicate_as`](Self::replicate_as), and remote copies are drawn
    /// between snapshots: each end decoded to `T` and interpolated as `T`,
    /// so a wire form that rounds rounds once.
    pub fn replicate_interpolated_as<T, W>(&mut self) -> Result<(), ReplicateError>
    where
        T: From<W> + Interpolate + 'static,
        W: Serialize + DeserializeOwned + for<'a> From<&'a T>,
    {
        self.set_replicate::<T>(ReplicateFns::interpolated_as::<T, W>())
    }

    fn set_replicate<T: 'static>(&mut self, fns: ReplicateFns) -> Result<(), ReplicateError> {
        let id = std::any::TypeId::of::<T>();
        let entry = self
            .entries
            .iter_mut()
            .find(|e| e.type_id == id)
            .ok_or(ReplicateError::NotRegistered(std::any::type_name::<T>()))?;
        entry.replicate = Some(fns);
        self.restamp();
        Ok(())
    }

    /// Every replicated type, in registration order.
    pub fn replicated(&self) -> Vec<ReplicatedComponent> {
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(entry, e)| {
                e.replicate.map(|fns| ReplicatedComponent {
                    entry,
                    name: e.name,
                    interpolated: fns.lerp.is_some(),
                })
            })
            .collect()
    }

    fn fns(&self, component: ReplicatedComponent) -> Result<ReplicateFns, ReplicateError> {
        self.entries
            .get(component.entry)
            .filter(|e| e.name == component.name)
            .and_then(|e| e.replicate)
            .ok_or(ReplicateError::UnknownHandle)
    }

    /// `entity`'s value of `component`, encoded for the wire; `None` when it
    /// has none.
    pub fn encode_replicated(
        &self,
        component: ReplicatedComponent,
        world: &World,
        entity: Entity,
    ) -> Option<Result<Vec<u8>, ReplicateError>> {
        match self.fns(component) {
            Ok(fns) => (fns.encode)(world, entity).map(|r| r.map_err(ReplicateError::from)),
            Err(error) => Some(Err(error)),
        }
    }

    /// Whether any entity of `world` has `component` — one storage's length,
    /// so a server reading the world once a snapshot can pass over a type
    /// no entity has (a 2D game's `Transform3D`) instead of asking every
    /// entity for it. `false` for a handle this registry did not issue.
    pub fn any_replicated(&self, component: ReplicatedComponent, world: &World) -> bool {
        self.fns(component).is_ok_and(|fns| (fns.present)(world))
    }

    /// Decodes `bytes` as `component` and puts it on `entity`, replacing
    /// any value there. Nothing changes when they will not decode.
    pub fn apply_replicated(
        &self,
        component: ReplicatedComponent,
        world: &mut World,
        entity: Entity,
        bytes: &[u8],
    ) -> Result<(), ReplicateError> {
        let fns = self.fns(component)?;
        (fns.apply)(world, entity, bytes).map_err(ReplicateError::from)
    }

    /// Takes `component` off `entity`, as the server says it no longer
    /// has one. Nothing for a handle this registry did not issue.
    pub fn remove_replicated(
        &self,
        component: ReplicatedComponent,
        world: &mut World,
        entity: Entity,
    ) {
        // Checked by name, as `fns` does: a handle kept from a registry
        // since rebuilt may index another component here.
        if let Some(entry) = self
            .entries
            .get(component.entry)
            .filter(|e| e.name == component.name)
        {
            (entry.remove)(world, entity);
        }
    }

    /// The encoded value `t` of the way from `from` to `to`, for an
    /// interpolated type; `None` for one that is not.
    pub fn lerp_replicated(
        &self,
        component: ReplicatedComponent,
        from: &[u8],
        to: &[u8],
        t: f32,
    ) -> Option<Result<Vec<u8>, ReplicateError>> {
        match self.fns(component) {
            Ok(fns) => fns
                .lerp
                .map(|(lerp, _)| lerp(from, to, t).map_err(ReplicateError::from)),
            Err(error) => Some(Err(error)),
        }
    }

    /// The value `t` of the way from `from` to `to`, put on `entity` —
    /// [`lerp_replicated`](Self::lerp_replicated) and
    /// [`apply_replicated`](Self::apply_replicated) in one, never encoded
    /// in between: what a client draws its remote entities with. `None`
    /// for a type that is not interpolated; nothing changes when either
    /// end will not decode.
    pub fn apply_lerped_replicated(
        &self,
        component: ReplicatedComponent,
        world: &mut World,
        entity: Entity,
        from: &[u8],
        to: &[u8],
        t: f32,
    ) -> Option<Result<(), ReplicateError>> {
        match self.fns(component) {
            Ok(fns) => fns
                .lerp
                .map(|(_, apply)| apply(world, entity, from, to, t).map_err(ReplicateError::from)),
            Err(error) => Some(Err(error)),
        }
    }
}

#[cfg(test)]
mod tests;
