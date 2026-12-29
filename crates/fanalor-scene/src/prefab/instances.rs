//! Finding a world's prefab instances, and bringing them all in step.

use fanalor_assets::AssetPath;
use fanalor_ecs::{Entity, World};

use std::collections::HashSet;

use super::membership::{members, Children};
use super::sync::{sync_with, SyncReport};
use super::{PrefabInstance, Prefabs};
use crate::format::{ComponentRegistry, SceneError};
use crate::hierarchy;

/// Every instance root in `world` not under another instance.
fn instance_roots(world: &World) -> Vec<Entity> {
    world
        .query::<PrefabInstance>()
        .map(|(entity, _)| entity)
        .filter(|&entity| is_outermost(world, entity))
        .collect()
}

/// Whether nothing above `entity`, an instance root, is another.
fn is_outermost(world: &World, entity: Entity) -> bool {
    hierarchy::ancestors(world, entity)
        .iter()
        .all(|&above| world.get::<PrefabInstance>(above).is_none())
}

/// Syncs every instance in `world` — after a whole world is read, so an
/// edit made to a prefab while its scene was closed reaches it. A prefab
/// that will not read leaves its instances as they are; an instance that
/// will not sync is logged and the rest go on.
///
/// A sync puts back whatever differs from the file and is not recorded as
/// an override, and what a game changes while it plays is not recorded:
/// for a scene read into a world being played, [`sync_among`].
pub fn sync_all(
    world: &mut World,
    registry: &ComponentRegistry,
    prefabs: &mut Prefabs,
) -> SyncReport {
    let roots = instance_roots(world);
    sync_roots(world, registry, prefabs, &roots, |_| true)
}

/// Syncs the instances among `entities` — what a scene just brought — as
/// [`sync_all`] does a world's; every other is left as it is.
///
/// Only an outermost one is synced, and with it the ones nested in it and
/// added to it, listed or not. One under another instance — a part of it,
/// or added to it — is passed over when the outer one is not listed: sync
/// that one, or this alone with [`sync_in`].
pub fn sync_among(
    world: &mut World,
    registry: &ComponentRegistry,
    prefabs: &mut Prefabs,
    entities: &[Entity],
) -> SyncReport {
    let roots: Vec<Entity> = entities
        .iter()
        .copied()
        .filter(|&entity| world.get::<PrefabInstance>(entity).is_some())
        .filter(|&entity| is_outermost(world, entity))
        .collect();
    sync_roots(world, registry, prefabs, &roots, |_| true)
}

/// Syncs the instances of `source` — after it is hot reloaded.
pub fn sync_source(
    world: &mut World,
    registry: &ComponentRegistry,
    prefabs: &mut Prefabs,
    source: &AssetPath,
) -> SyncReport {
    let roots = instance_roots(world);
    sync_roots(world, registry, prefabs, &roots, |path| path == source)
}

/// Syncs the instances of every prefab in `sources` — what
/// [`Prefabs::reload`] answers: the file that changed, and every variant
/// and outer prefab that follows it.
pub fn sync_sources(
    world: &mut World,
    registry: &ComponentRegistry,
    prefabs: &mut Prefabs,
    sources: &[AssetPath],
) -> SyncReport {
    if sources.is_empty() {
        return SyncReport::default();
    }
    let roots = instance_roots(world);
    sync_roots(world, registry, prefabs, &roots, |path| {
        sources.contains(path)
    })
}

/// Syncs the instance at `root` with its file, then every instance added
/// to it with its own, and so on inwards: the outer one first, so it never
/// takes an added one's parts for its own.
pub fn sync_in(
    world: &mut World,
    registry: &ComponentRegistry,
    prefabs: &mut Prefabs,
    root: Entity,
) -> Result<SyncReport, SceneError> {
    let mut total = SyncReport::default();
    let children = Children::of(world);
    sync_tree(
        world,
        registry,
        prefabs,
        root,
        &children,
        &|_| true,
        &mut total,
    )?;
    Ok(total)
}

/// Syncs the outermost instances `roots` and the ones added to them, each
/// when `matches` its file.
fn sync_roots(
    world: &mut World,
    registry: &ComponentRegistry,
    prefabs: &mut Prefabs,
    roots: &[Entity],
    matches: impl Fn(&AssetPath) -> bool,
) -> SyncReport {
    let mut total = SyncReport::default();
    if roots.is_empty() {
        return total;
    }
    // An outermost root is an instance in its own right, whatever a file
    // from before stage 126 says: remembered, so it stays one when moved
    // under another instance.
    for &root in roots {
        if let Some(link) = world.get_mut::<PrefabInstance>(root) {
            link.own = true;
        }
    }
    // Gathered once: the syncs below change only their own instances.
    let children = Children::of(world);
    for &root in roots {
        if !world.is_alive(root) {
            continue;
        }
        // Logged where it failed; the rest go on.
        sync_tree(
            world, registry, prefabs, root, &children, &matches, &mut total,
        )
        .ok();
    }
    if !total.is_empty() {
        log::info!(
            "prefab instances: {} components updated, {} entities spawned, {} despawned, {} adopted",
            total.changed,
            total.spawned,
            total.despawned,
            total.adopted
        );
    }
    total
}

/// The instance at `root` and the ones added to it, inwards, each synced
/// when `matches` its file. An instance that will not sync is logged and
/// the rest go on; the first error is answered.
fn sync_tree(
    world: &mut World,
    registry: &ComponentRegistry,
    prefabs: &mut Prefabs,
    root: Entity,
    children: &Children,
    matches: &dyn Fn(&AssetPath) -> bool,
    total: &mut SyncReport,
) -> Result<(), SceneError> {
    let mut first_error = None;
    let mut queue = vec![root];
    let mut seen = HashSet::new();
    while let Some(at) = queue.pop() {
        if !world.is_alive(at) || !seen.insert(at) {
            continue;
        }
        let Some(source) = world.get::<PrefabInstance>(at).map(|l| l.source.clone()) else {
            continue;
        };
        if !matches(&source) {
            queue.extend(members(world, at, children).1);
            continue;
        }
        let handle = prefabs.load(&source);
        match sync_with(world, registry, prefabs.get(handle), at, children) {
            Ok((report, inner)) => {
                total.add(report);
                queue.extend(inner);
            }
            Err(error) => {
                log::error!(
                    "could not bring an instance of {} in step with it: {error}",
                    source.as_str()
                );
                first_error.get_or_insert(error);
            }
        }
    }
    first_error.map_or(Ok(()), Err)
}
