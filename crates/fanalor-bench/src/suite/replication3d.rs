//! A snapshot of a thousand `Transform3D`s, encoded and diffed against the
//! last acknowledged one, as a server builds it: through the registry's
//! wire form (`Transform3DWire`, stage 156) and, beside it, the plain
//! postcard form it replaced. [`snapshot_bytes`] is what each puts on the
//! wire when everything moved.

use fanalor_core::net::encode;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{ComponentRegistry, ReplicatedComponent, Transform3D};

use super::Bench;
use crate::harness::{iter, measure};

const ENTITIES: usize = 1000;

pub(super) fn benches() -> Vec<Bench> {
    vec![
        Bench::new("replication3d/encode-diff/1k-transforms", 15.0, |config| {
            let (wire, plain) = snapshot_bytes();
            log::info!("a snapshot of 1k moved Transform3Ds: {wire} bytes, {plain} as postcard");
            let (world, entities) = moved(1);
            let wire = Wire::new();
            let wire = |world: &World, entity: Entity| wire.encode(world, entity);
            let acked = encoded(&moved(0).0, &entities, &wire);
            measure(
                &config.steady(),
                1,
                iter(|| changed_bytes(&world, &entities, &acked, &wire)),
            )
            .into()
        }),
        // The form 156 replaced, kept as the yardstick: almost all
        // allocation, and moved 25–37 % by where the linker puts the
        // allocator's callers when nothing in it changed (stage 160, d150).
        Bench::new(
            "replication3d/encode-diff-postcard/1k-transforms",
            40.0,
            |config| {
                let (world, entities) = moved(1);
                let acked = encoded(&moved(0).0, &entities, &postcard);
                measure(
                    &config.steady(),
                    1,
                    iter(|| changed_bytes(&world, &entities, &acked, &postcard)),
                )
                .into()
            },
        ),
    ]
}

/// `Transform3D`'s wire form, through the default registry as a server
/// encodes it.
struct Wire {
    registry: ComponentRegistry,
    transform: ReplicatedComponent,
}

impl Wire {
    fn new() -> Self {
        let registry = ComponentRegistry::with_defaults();
        let transform = registry
            .replicated()
            .into_iter()
            .find(|c| c.name == Transform3D::NAME)
            .expect("the defaults replicate Transform3D");
        Self {
            registry,
            transform,
        }
    }

    /// `entity`'s `Transform3D` on the wire; nothing for none.
    fn encode(&self, world: &World, entity: Entity) -> Vec<u8> {
        self.registry
            .encode_replicated(self.transform, world, entity)
            .and_then(Result::ok)
            .unwrap_or_default()
    }
}

/// `entity`'s `Transform3D` as plain postcard: ten `f32`s.
fn postcard(world: &World, entity: Entity) -> Vec<u8> {
    world
        .get::<Transform3D>(entity)
        .and_then(|t| encode(t).ok())
        .unwrap_or_default()
}

/// A thousand bodies, uniformly scaled, at `tick` of their motion — each
/// turning and moving a little every tick, as a crowd does.
fn moved(tick: u32) -> (World, Vec<Entity>) {
    let mut world = World::new();
    let entities = (0..ENTITIES)
        .map(|n| {
            let (n, t) = (n as f32, tick as f32);
            let entity = world.spawn();
            let transform = Transform3D::from_translation(Vec3::new(
                (n * 0.37).sin() * 100.0 + t * 0.05,
                (n * 0.11).cos() * 2.0,
                (n * 0.53).cos() * 100.0,
            ))
            .with_rotation(Quat::from_euler(
                fanalor_render::glam::EulerRot::YXZ,
                n * 0.7 + t * 0.02,
                (n * 0.3).sin() * 0.2,
                0.0,
            ))
            .with_scale(Vec3::splat(1.0 + (n * 0.17).sin().abs()));
            world.insert(entity, transform);
            entity
        })
        .collect();
    (world, entities)
}

/// Each of `entities` encoded by `form`.
fn encoded(
    world: &World,
    entities: &[Entity],
    form: &impl Fn(&World, Entity) -> Vec<u8>,
) -> Vec<Vec<u8>> {
    entities.iter().map(|&e| form(world, e)).collect()
}

/// The bytes a snapshot carries: each of `entities` encoded by `form`, and
/// those whose encoding differs from the `acked` one's.
fn changed_bytes(
    world: &World,
    entities: &[Entity],
    acked: &[Vec<u8>],
    form: &impl Fn(&World, Entity) -> Vec<u8>,
) -> usize {
    entities
        .iter()
        .zip(acked)
        .map(|(&entity, acked)| (form(world, entity), acked))
        .filter(|(bytes, acked)| bytes != *acked)
        .map(|(bytes, _)| bytes.len())
        .sum()
}

/// What a snapshot of the thousand carries when every one moved: the wire
/// form's bytes and plain postcard's.
fn snapshot_bytes() -> (usize, usize) {
    let (world, entities) = moved(1);
    let acked_world = moved(0).0;
    let wire = Wire::new();
    let wire = |world: &World, entity: Entity| wire.encode(world, entity);
    let wire_acked = encoded(&acked_world, &entities, &wire);
    let plain_acked = encoded(&acked_world, &entities, &postcard);
    (
        changed_bytes(&world, &entities, &wire_acked, &wire),
        changed_bytes(&world, &entities, &plain_acked, &postcard),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_snapshot_of_moved_transforms_is_23_bytes_each_where_postcard_took_40() {
        let (wire, plain) = snapshot_bytes();
        assert_eq!(plain, ENTITIES * 40, "ten f32s each");
        assert_eq!(wire, ENTITIES * 23, "uniformly scaled");
    }

    #[test]
    fn nothing_moved_is_nothing_sent() {
        let (world, entities) = moved(3);
        let wire = Wire::new();
        let wire = |world: &World, entity: Entity| wire.encode(world, entity);
        let acked = encoded(&world, &entities, &wire);
        assert_eq!(changed_bytes(&world, &entities, &acked, &wire), 0);
    }
}
