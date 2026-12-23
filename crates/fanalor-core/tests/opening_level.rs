//! A networked session's levels: both ends hold each level entity under the
//! file's id, so a client's copy — the sprite the level gave it — is the
//! server's, not swept and sent back bare. For the opening level a game's
//! binary asks for (`App::load_scene`), for a scene change over frames on
//! both ends in either order (`change_scene`), and for a level reloaded
//! over a persistent entity it also holds. A replicated prefab instance the
//! client set aside arrives whole, in step with its prefab, its parts under
//! the server's ids (#253).

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use fanalor_assets::AssetPath;
use fanalor_core::net::{MemoryNetwork, NetConfig};
use fanalor_core::replication::ReplicationConfig;
use fanalor_core::{App, Headless};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::{
    ComponentRegistry, Name, Persistent, PrefabInstance, PrefabPart, Replicated, SceneId, Sprite2D,
    Transform2D,
};
use fanalor_testkit::scratch_root;

const FRAME: f32 = 1.0 / 60.0;

/// Writes `scenes/<name>.ron`: a wall, and the coin `coin` names — a
/// replicated entity that is no prefab instance, with a sprite of its own
/// and a glow under it that only draws.
fn write_level(root: &Path, name: &str, coin: Option<SceneId>) {
    let mut level = World::new();
    let wall = level.spawn();
    level.insert(wall, SceneId::new());
    level.insert(wall, Name::new("Wall"));
    level.insert(wall, Transform2D::default());
    if let Some(id) = coin {
        let coin = level.spawn();
        level.insert(coin, id);
        level.insert(coin, Name::new("Coin"));
        level.insert(coin, Transform2D::from_translation(Vec2::new(1.0, 2.0)));
        level.insert(coin, Sprite2D::default().with_sort_order(7));
        level.insert(coin, Replicated::default());
        let glow = level.spawn();
        level.insert(glow, SceneId::new());
        level.insert(glow, Name::new("Glow"));
        level.insert(glow, Transform2D::default());
        fanalor_scene::hierarchy::set_parent(&mut level, glow, coin).expect("parents");
    }
    save(root, name, &level);
}

fn save(root: &Path, name: &str, level: &World) {
    let file = fanalor_scene::format::to_scene_file(level, &ComponentRegistry::with_defaults())
        .expect("saves");
    std::fs::create_dir_all(root.join("scenes")).expect("a folder");
    std::fs::write(
        root.join(format!("scenes/{name}.ron")),
        ron::to_string(&file).expect("serialises"),
    )
    .expect("writes");
}

fn scene(name: &str) -> AssetPath {
    AssetPath::new(&format!("scenes/{name}.ron")).expect("a path")
}

fn step(server: &mut Headless, client: &mut Headless, frames: u32) {
    for _ in 0..frames {
        server.step(1, FRAME);
        client.step(1, FRAME);
        // The rest of a frame, in which the load pool reads.
        std::thread::sleep(Duration::from_micros(500));
    }
}

/// The client's replicated entities.
fn replicated(client: &Headless) -> Vec<Entity> {
    client
        .world()
        .query::<Replicated>()
        .map(|(entity, _)| entity)
        .collect()
}

fn named(world: &World, name: &str) -> usize {
    world
        .query::<Name>()
        .filter(|(_, n)| n.as_str() == name)
        .count()
}

/// The client's one coin is the level's: under the file's id, its sprite
/// and glow its own, and moved where the server moves it.
fn assert_dressed(server: &mut Headless, client: &mut Headless, coin_id: SceneId) {
    let coins = replicated(client);
    assert_eq!(coins.len(), 1, "one coin");
    let world = client.world();
    assert_eq!(world.get::<SceneId>(coins[0]), Some(&coin_id));
    assert_eq!(
        world.get::<Sprite2D>(coins[0]).map(|s| s.sort_order),
        Some(7),
        "the level's own sprite kept"
    );
    assert_eq!(named(world, "Glow"), 1, "its glow, once");
    let ours: Vec<Entity> = server
        .world()
        .query::<Replicated>()
        .map(|(e, _)| e)
        .collect();
    for entity in ours {
        if let Some(t) = server.world_mut().get_mut::<Transform2D>(entity) {
            t.translation = Vec2::new(5.0, 6.0);
        }
    }
    step(server, client, 60);
    let coins = replicated(client);
    assert_eq!(
        client
            .world()
            .get::<Transform2D>(coins[0])
            .map(|t| t.translation),
        Some(Vec2::new(5.0, 6.0)),
        "the server's copy"
    );
}

/// A server and a client of one session, each with a tick that changes to
/// `next` (over frames, behind no screen) once its flag is set.
fn session(root: &Path, first: &str, next: &str) -> Session {
    session_by(root, first, next, true)
}

/// [`session`], each end going to `next` with `load_scene`, in one frame.
fn session_loading(root: &Path, first: &str, next: &str) -> Session {
    session_by(root, first, next, false)
}

/// A server, a client, and the flags that send each to the next level.
type Session = (Headless, Headless, Rc<Cell<bool>>, Rc<Cell<bool>>);

fn session_by(root: &Path, first: &str, next: &str, over_frames: bool) -> Session {
    session_with(root, first, next, over_frames, ReplicationConfig::default())
}

/// [`session_by`], both ends replicating with `config`.
fn session_with(
    root: &Path,
    first: &str,
    next: &str,
    over_frames: bool,
    config: ReplicationConfig,
) -> Session {
    let network = MemoryNetwork::new();
    let transport = network.endpoint();
    let address = transport.address();
    let app = |go: Rc<Cell<bool>>| {
        let next = scene(next);
        let mut app = App::default()
            .with_asset_root(root)
            .with_replication(config.clone())
            .with_update(move |tick| {
                if go.replace(false) {
                    if over_frames {
                        tick.change_scene(&next, None);
                    } else {
                        tick.load_scene(&next);
                    }
                }
            });
        app.load_scene(&scene(first));
        app
    };
    let (go_server, go_client) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
    let mut server = Headless::new(app(go_server.clone()));
    server.net_mut().host_on(transport, NetConfig::default());
    let mut client = Headless::new(app(go_client.clone()));
    client
        .net_mut()
        .join_on(network.endpoint(), address, NetConfig::default());
    step(&mut server, &mut client, 90);
    assert!(client.net().local_id().is_some(), "joined");
    (server, client, go_server, go_client)
}

#[test]
fn a_client_s_opening_level_is_the_server_s_by_id() {
    let root = scratch_root();
    let coin_id = SceneId::new();
    write_level(&root, "level", Some(coin_id));

    let network = MemoryNetwork::new();
    let transport = network.endpoint();
    let address = transport.address();
    // A dedicated server opens its scene as authored.
    let mut server = Headless::open(
        App::default()
            .with_asset_root(&root)
            .with_replication(ReplicationConfig::default()),
        &scene("level"),
    )
    .expect("opens");
    server.net_mut().host_on(transport, NetConfig::default());

    // The client as a game's binary starts: its first scene asked for, and
    // the session joined before that frame is over.
    let mut app = App::default()
        .with_asset_root(&root)
        .with_replication(ReplicationConfig::default());
    app.load_scene(&scene("level"));
    let mut client = Headless::new(app);
    client
        .net_mut()
        .join_on(network.endpoint(), address, NetConfig::default());
    step(&mut server, &mut client, 90);
    assert!(client.net().local_id().is_some(), "joined");

    assert_dressed(&mut server, &mut client, coin_id);
    let stats = client
        .net()
        .replication()
        .and_then(|r| r.client())
        .map(|c| c.stats())
        .expect("a client");
    assert_eq!(stats.out_of_interest, 0, "nothing swept: {stats:?}");
}

#[test]
fn a_level_both_ends_change_to_is_the_server_s_copy_with_the_level_s_sprite() {
    // Together, the server first, the client first: the server's spawn of
    // the coin may come before the client has read the level, while it is
    // spawning it, or after.
    for (server_lead, client_lead) in [(0, 0), (0, 30), (30, 0)] {
        let root = scratch_root();
        let coin_id = SceneId::new();
        write_level(&root, "a", None);
        write_level(&root, "b", Some(coin_id));
        let (mut server, mut client, go_server, go_client) = session(&root, "a", "b");
        assert!(replicated(&client).is_empty(), "nothing replicated in a");

        go_server.set(true);
        step(&mut server, &mut client, server_lead);
        go_client.set(true);
        step(&mut server, &mut client, client_lead);
        step(&mut server, &mut client, 120);
        assert_dressed(&mut server, &mut client, coin_id);
    }
}

#[test]
fn a_level_reloaded_over_a_persistent_entity_it_holds_leaves_one_of_it() {
    let root = scratch_root();
    // A level whose HUD is persistent: it outlives a change, and the level
    // reloaded holds it again.
    let hud_id = SceneId::new();
    let mut level = World::new();
    let hud = level.spawn();
    level.insert(hud, hud_id);
    level.insert(hud, Name::new("Hud"));
    level.insert(hud, Persistent);
    let label = level.spawn();
    level.insert(label, SceneId::new());
    level.insert(label, Name::new("Label"));
    fanalor_scene::hierarchy::set_parent(&mut level, label, hud).expect("parents");
    save(&root, "level", &level);

    let reload = Rc::new(Cell::new(0u8));
    let asked = reload.clone();
    let mut app = App::default()
        .with_asset_root(&root)
        .with_replication(ReplicationConfig::default())
        .with_update(move |tick| match asked.replace(0) {
            1 => tick.load_scene(&scene("level")),
            2 => tick.change_scene(&scene("level"), None),
            _ => {}
        });
    app.load_scene(&scene("level"));
    let mut game = Headless::new(app);
    game.step(2, FRAME);
    for (how, label) in [(1, "load_scene"), (2, "change_scene")] {
        reload.set(how);
        for _ in 0..30 {
            game.step(1, FRAME);
            std::thread::sleep(Duration::from_micros(500));
        }
        let world = game.world();
        assert_eq!(named(world, "Hud"), 1, "{label}: the persistent one alone");
        assert_eq!(named(world, "Label"), 1, "{label}: and what hangs under it");
        let holding = world
            .query::<SceneId>()
            .filter(|(_, id)| **id == hud_id)
            .count();
        assert_eq!(holding, 1, "{label}: one entity under its id");
    }
}

#[test]
fn a_level_entity_the_server_no_longer_has_does_not_come_back_on_a_client() {
    // The server moves on to b and its coin is taken; then the client
    // loads b, in one frame or over several.
    for change in [false, true] {
        let root = scratch_root();
        let coin_id = SceneId::new();
        write_level(&root, "a", None);
        write_level(&root, "b", Some(coin_id));
        let (mut server, mut client, go_server, go_client) = if change {
            session(&root, "a", "b")
        } else {
            session_loading(&root, "a", "b")
        };
        go_server.set(true);
        step(&mut server, &mut client, 30);
        let theirs: Vec<Entity> = server
            .world()
            .query::<Replicated>()
            .map(|(e, _)| e)
            .collect();
        assert_eq!(theirs.len(), 1, "the server's coin");
        for coin in theirs {
            fanalor_scene::hierarchy::despawn_recursive(server.world_mut(), coin);
        }
        step(&mut server, &mut client, 30);
        go_client.set(true);
        step(&mut server, &mut client, 150);
        assert!(
            replicated(&client).is_empty(),
            "change {change}: no ghost of the taken coin"
        );
        assert_eq!(named(client.world(), "Coin"), 0, "change {change}");
        assert_eq!(named(client.world(), "Wall"), 1, "change {change}: b is in");
    }
}

#[test]
fn a_level_entity_asked_for_again_comes_back_though_the_asks_are_lost() {
    use fanalor_core::net::{Conditioned, LinkConditions};

    let root = scratch_root();
    let coin_id = SceneId::new();
    write_level(&root, "a", None);
    write_level(&root, "b", Some(coin_id));
    let network = MemoryNetwork::new();
    let transport = network.endpoint();
    let address = transport.address();
    let app = |go: Rc<Cell<bool>>| {
        let next = scene("b");
        let mut app = App::default()
            .with_asset_root(&root)
            .with_replication(ReplicationConfig::default())
            .with_update(move |tick| {
                if go.replace(false) {
                    tick.change_scene(&next, None);
                }
            });
        app.load_scene(&scene("a"));
        app
    };
    let (go_server, go_client) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
    let mut server = Headless::new(app(go_server.clone()));
    server.net_mut().host_on(transport, NetConfig::default());
    let link = Conditioned::new(network.endpoint(), LinkConditions::default(), 7);
    let control = link.control();
    let mut client = Headless::new(app(go_client.clone()));
    client
        .net_mut()
        .join_on(link, address, NetConfig::default());
    step(&mut server, &mut client, 90);

    // The server changes first, so its coin reaches the client in a, and
    // the client's change sweeps it: the client must ask for it again,
    // while everything it sends is lost.
    go_server.set(true);
    step(&mut server, &mut client, 40);
    control.set(LinkConditions {
        loss: 1.0,
        ..LinkConditions::default()
    });
    go_client.set(true);
    step(&mut server, &mut client, 20);
    control.set(LinkConditions::default());
    step(&mut server, &mut client, 120);
    let coins = replicated(&client);
    assert_eq!(coins.len(), 1, "asked for until it came");
    assert_eq!(
        client
            .world()
            .get::<Sprite2D>(coins[0])
            .map(|s| s.sort_order),
        Some(7)
    );
}

#[test]
fn an_ask_for_an_entity_the_server_despawned_meanwhile_is_answered() {
    use fanalor_core::net::{Conditioned, LinkConditions};

    let root = scratch_root();
    write_level(&root, "b", Some(SceneId::new()));
    let network = MemoryNetwork::new();
    let link = Conditioned::new(network.endpoint(), LinkConditions::default(), 3);
    let control = link.control();
    let address = link.inner().address();
    let app = || {
        let mut app = App::default()
            .with_asset_root(&root)
            .with_replication(ReplicationConfig::default());
        app.load_scene(&scene("b"));
        app
    };
    let mut server = Headless::new(app());
    server.net_mut().host_on(link, NetConfig::default());
    let mut client = Headless::new(app());
    client
        .net_mut()
        .join_on(network.endpoint(), address, NetConfig::default());
    step(&mut server, &mut client, 90);
    let pending = |client: &Headless| {
        client
            .net()
            .replication()
            .and_then(|r| r.client())
            .map(|c| c.resync_pending())
    };

    // The client's copy goes (the game despawned it), and the server's
    // next update of it makes the client ask for it whole again.
    for coin in replicated(&client) {
        client.world_mut().despawn(coin);
    }
    let theirs: Vec<Entity> = server
        .world()
        .query::<Replicated>()
        .map(|(e, _)| e)
        .collect();
    for &coin in &theirs {
        if let Some(t) = server.world_mut().get_mut::<Transform2D>(coin) {
            t.translation.x += 1.0;
        }
    }
    step(&mut server, &mut client, 1);
    assert_eq!(pending(&client), Some(1), "asked");

    // The answer is lost while the server starts the coin over, and the
    // coin is despawned before any of it lands: no spawn was ever sent,
    // so no despawn is owed — but the ask is still answered.
    control.set(LinkConditions {
        loss: 1.0,
        ..LinkConditions::default()
    });
    step(&mut server, &mut client, 10);
    for &coin in &theirs {
        fanalor_scene::hierarchy::despawn_recursive(server.world_mut(), coin);
    }
    step(&mut server, &mut client, 1);
    control.set(LinkConditions::default());
    step(&mut server, &mut client, 180);
    assert_eq!(pending(&client), Some(0), "the ask settled");
    assert!(replicated(&client).is_empty());
}

/// The house prefab's records: the house, its roof, its flag.
#[derive(Clone, Copy)]
struct House {
    house: SceneId,
    roof: SceneId,
    flag: SceneId,
}

/// What `prefabs/house.prefab.ron` holds besides the replicated house and
/// the roof under it.
#[derive(Clone, Copy, Default)]
struct HouseHas {
    /// A replicated flag beside the roof, with a sprite of its own: the
    /// server sends it in a spawn of its own.
    flag: bool,
    /// The roof replicated too.
    roof_replicated: bool,
}

/// Writes `prefabs/house.prefab.ron` with the records `ids` names.
fn write_house(root: &Path, ids: House, has: HouseHas) {
    let mut prefab = World::new();
    let part = |world: &mut World, id: SceneId, name: &str| {
        let entity = world.spawn();
        world.insert(entity, id);
        world.insert(entity, Name::new(name));
        world.insert(entity, Transform2D::default());
        entity
    };
    let house = part(&mut prefab, ids.house, "House");
    prefab.insert(house, Replicated::default());
    let roof = part(&mut prefab, ids.roof, "Roof");
    if has.roof_replicated {
        prefab.insert(roof, Replicated::default());
    }
    fanalor_scene::hierarchy::set_parent(&mut prefab, roof, house).expect("parents");
    if has.flag {
        let flag = part(&mut prefab, ids.flag, "Flag");
        prefab.insert(flag, Replicated::default());
        prefab.insert(flag, Sprite2D::default().with_sort_order(3));
        fanalor_scene::hierarchy::set_parent(&mut prefab, flag, house).expect("parents");
    }
    let registry = ComponentRegistry::with_defaults();
    let file = fanalor_scene::prefab::fragment(&prefab, &registry, house).expect("cut");
    std::fs::create_dir_all(root.join("prefabs")).expect("a folder");
    fanalor_scene::format::write(&file, &root.join("prefabs/house.prefab.ron")).expect("written");
}

fn house_ids() -> House {
    House {
        house: SceneId::new(),
        roof: SceneId::new(),
        flag: SceneId::new(),
    }
}

fn house_path() -> AssetPath {
    AssetPath::new("prefabs/house.prefab.ron").expect("a path")
}

/// Writes `scenes/village.ron`: one instance of the house under `id`,
/// saved as its root alone, or whole — its roof under the id the sync
/// derives — when `whole`.
fn write_village(root: &Path, id: SceneId, ids: House, whole: bool) {
    write_village_with(root, id, ids, whole, None);
}

/// [`write_village`], and the flag saved in the level under `flag`'s id —
/// a fresh one, as an instance placed in the editor gives its parts.
fn write_village_with(root: &Path, id: SceneId, ids: House, whole: bool, flag: Option<SceneId>) {
    let mut level = World::new();
    let copy = level.spawn();
    level.insert(copy, id);
    level.insert(copy, Name::new("House"));
    level.insert(copy, Transform2D::default());
    level.insert(copy, Replicated::default());
    level.insert(copy, PrefabInstance::new(house_path()));
    level.insert(copy, PrefabPart::new(ids.house));
    if whole {
        let roof = level.spawn();
        level.insert(roof, SceneId::derived(id, ids.roof));
        level.insert(roof, Name::new("Roof"));
        level.insert(roof, Transform2D::default());
        level.insert(roof, PrefabPart::new(ids.roof));
        fanalor_scene::hierarchy::set_parent(&mut level, roof, copy).expect("parents");
    }
    if let Some(flag_id) = flag {
        let pole = level.spawn();
        level.insert(pole, flag_id);
        level.insert(pole, Name::new("Flag"));
        level.insert(pole, Transform2D::default());
        level.insert(pole, Replicated::default());
        level.insert(pole, Sprite2D::default().with_sort_order(3));
        level.insert(pole, PrefabPart::new(ids.flag));
        fanalor_scene::hierarchy::set_parent(&mut level, pole, copy).expect("parents");
    }
    save(root, "village", &level);
}

/// The entities of `world` named `name`.
fn all_named(world: &World, name: &str) -> Vec<Entity> {
    world
        .query::<Name>()
        .filter(|(_, n)| n.as_str() == name)
        .map(|(entity, _)| entity)
        .collect()
}

/// The ids of the entities of `world` named `name`.
fn ids_named(world: &World, name: &str) -> Vec<SceneId> {
    all_named(world, name)
        .into_iter()
        .filter_map(|entity| world.get::<SceneId>(entity).copied())
        .collect()
}

/// Steps both ends until `done` holds of the client, 600 frames at most.
fn step_until(server: &mut Headless, client: &mut Headless, done: impl Fn(&Headless) -> bool) {
    for _ in 0..600 {
        if done(client) {
            return;
        }
        step(server, client, 1);
    }
}

/// The client's village house is in: `replicas` replicated entities, a roof.
fn village_in(client: &Headless, replicas: usize) -> bool {
    replicated(client).len() == replicas && !all_named(client.world(), "Roof").is_empty()
}

/// A server and a client, joined in an empty level, both gone on to the
/// village — `over_frames` or with `load_scene` — once the client is one:
/// what it loads then of the server's sets the replicated house aside.
fn village_session(root: &Path, over_frames: bool, replicas: usize) -> (Headless, Headless) {
    write_level(root, "a", None);
    let (mut server, mut client, go_server, go_client) =
        session_by(root, "a", "village", over_frames);
    go_server.set(true);
    go_client.set(true);
    step_until(&mut server, &mut client, |c| village_in(c, replicas));
    // And a few more: nothing comes after.
    step(&mut server, &mut client, 10);
    (server, client)
}

/// The one entity of the client named `name` hangs under the house `id`.
fn assert_under_house(client: &Headless, name: &str, id: SceneId) {
    let world = client.world();
    let found = all_named(world, name);
    assert_eq!(found.len(), 1, "one {name}");
    let parent = fanalor_scene::hierarchy::parent_of(world, found[0]).expect("under the house");
    assert_eq!(
        world.get::<SceneId>(parent),
        Some(&id),
        "{name} under the house"
    );
}

#[test]
fn a_client_s_level_instance_saved_as_its_root_arrives_whole() {
    // #253: the house is replicated, so the client sets its record aside
    // for the server's copy, and spawns it from that record when the
    // server sends it — the root alone, its roof never brought in step.
    let root = scratch_root();
    let ids = house_ids();
    write_house(&root, ids, HouseHas::default());
    let village = SceneId::new();
    write_village(&root, village, ids, false);
    for over_frames in [false, true] {
        let (server, client) = village_session(&root, over_frames, 1);
        assert_eq!(replicated(&client).len(), 1, "one house");
        assert_under_house(&client, "Roof", village);
        // Both ends derive the part's id from the instance's and the record's.
        let roofs = ids_named(client.world(), "Roof");
        assert_eq!(roofs, vec![SceneId::derived(village, ids.roof)]);
        assert_eq!(ids_named(server.world(), "Roof"), roofs);
    }
}

/// The client's flags: whatever stands for the house prefab's flag — a
/// part of that record, one named so, or a replicated entity that is not
/// the house (the server's spawn of the flag, which brings no name).
fn flags(world: &World, ids: House) -> Vec<Entity> {
    let mut found: Vec<Entity> = world
        .query::<PrefabPart>()
        .filter(|(_, part)| part.record == ids.flag)
        .map(|(entity, _)| entity)
        .chain(all_named(world, "Flag"))
        .chain(
            world
                .query::<Replicated>()
                .map(|(entity, _)| entity)
                .filter(|&entity| world.get::<PrefabInstance>(entity).is_none()),
        )
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

#[test]
fn a_client_s_level_instance_s_replicated_part_is_the_server_s_alone() {
    // The flag is the server's entity, sent on its own and named no
    // prefab: the part the client's sync adds goes, and the server's spawn
    // is the flag — its replicated components alone, as a prefab spawned
    // by path has them.
    let root = scratch_root();
    let ids = house_ids();
    let has = HouseHas {
        flag: true,
        ..HouseHas::default()
    };
    write_house(&root, ids, has);
    let village = SceneId::new();
    write_village(&root, village, ids, false);
    for over_frames in [false, true] {
        let (mut server, mut client) = village_session(&root, over_frames, 2);
        assert_eq!(replicated(&client).len(), 2, "the house and its flag");
        let flag_id = SceneId::derived(village, ids.flag);
        let found = flags(client.world(), ids);
        assert_eq!(found.len(), 1, "one flag, no second copy");
        assert_eq!(client.world().get::<SceneId>(found[0]), Some(&flag_id));
        assert_eq!(ids_named(server.world(), "Flag"), vec![flag_id]);
        // The one the server moves.
        let theirs = all_named(server.world(), "Flag")[0];
        if let Some(t) = server.world_mut().get_mut::<Transform2D>(theirs) {
            t.translation = Vec2::new(5.0, 6.0);
        }
        step(&mut server, &mut client, 60);
        assert_eq!(
            client
                .world()
                .get::<Transform2D>(found[0])
                .map(|t| t.translation),
            Some(Vec2::new(5.0, 6.0)),
            "the server's flag"
        );
    }
}

#[test]
fn a_flag_the_server_took_does_not_come_back_on_a_client() {
    // The server goes to the village first and takes the flag; then the
    // client goes. Its sync of the house adds a flag the server will never
    // send.
    let root = scratch_root();
    let ids = house_ids();
    let has = HouseHas {
        flag: true,
        ..HouseHas::default()
    };
    write_house(&root, ids, has);
    let village = SceneId::new();
    write_village(&root, village, ids, false);
    write_level(&root, "a", None);
    for over_frames in [false, true] {
        let (mut server, mut client, go_server, go_client) =
            session_by(&root, "a", "village", over_frames);
        go_server.set(true);
        for _ in 0..600 {
            if !all_named(server.world(), "Flag").is_empty() {
                break;
            }
            step(&mut server, &mut client, 1);
        }
        let theirs = all_named(server.world(), "Flag");
        assert_eq!(theirs.len(), 1, "the server's flag");
        server.world_mut().despawn(theirs[0]);
        step(&mut server, &mut client, 10);
        go_client.set(true);
        step_until(&mut server, &mut client, |c| village_in(c, 1));
        step(&mut server, &mut client, 60);

        assert_eq!(replicated(&client).len(), 1, "the house alone");
        assert!(flags(client.world(), ids).is_empty(), "no flag");
        assert_under_house(&client, "Roof", village);
    }
}

#[test]
fn a_level_s_flag_sent_in_a_later_snapshot_is_not_doubled() {
    // Saved whole, the flag under the level's own id; one entity a
    // snapshot, so the house comes back before the flag does.
    let root = scratch_root();
    let ids = house_ids();
    let has = HouseHas {
        flag: true,
        ..HouseHas::default()
    };
    write_house(&root, ids, has);
    let village = SceneId::new();
    let flag_id = SceneId::new();
    write_village_with(&root, village, ids, true, Some(flag_id));
    write_level(&root, "a", None);
    for over_frames in [false, true] {
        let config = ReplicationConfig::default().with_bytes_per_snapshot(1);
        let (mut server, mut client, go_server, go_client) =
            session_with(&root, "a", "village", over_frames, config);
        go_server.set(true);
        go_client.set(true);
        step_until(&mut server, &mut client, |c| village_in(c, 2));
        step(&mut server, &mut client, 60);

        let found = flags(client.world(), ids);
        assert_eq!(found.len(), 1, "one flag");
        assert_eq!(client.world().get::<SceneId>(found[0]), Some(&flag_id));
        assert_under_house(&client, "Flag", village);
        assert_eq!(replicated(&client).len(), 2, "the house and its flag");
    }
}

#[test]
fn a_part_its_prefab_made_replicated_since_stays_in_a_client_s_instance() {
    // Saved whole when the roof only drew; the prefab replicates it now. The
    // sync puts `Replicated` on the roof the level brought: it is that roof,
    // not a part the sync spawned, and stays — the server's copy is it.
    let root = scratch_root();
    let ids = house_ids();
    write_house(&root, ids, HouseHas::default());
    let village = SceneId::new();
    write_village(&root, village, ids, true);
    let has = HouseHas {
        roof_replicated: true,
        ..HouseHas::default()
    };
    write_house(&root, ids, has);
    let (server, client) = village_session(&root, false, 2);
    assert_eq!(replicated(&client).len(), 2, "the house and its roof");
    assert_under_house(&client, "Roof", village);
    assert_eq!(
        ids_named(client.world(), "Roof"),
        ids_named(server.world(), "Roof")
    );
}

#[test]
fn a_part_made_replicated_since_that_the_server_took_does_not_come_back() {
    // As above, but the server takes the roof before the client arrives:
    // the client's roof, replicated now, waits for a spawn that never
    // comes, set aside rather than standing in the world.
    let root = scratch_root();
    let ids = house_ids();
    write_house(&root, ids, HouseHas::default());
    let village = SceneId::new();
    write_village(&root, village, ids, true);
    let has = HouseHas {
        roof_replicated: true,
        ..HouseHas::default()
    };
    write_house(&root, ids, has);
    write_level(&root, "a", None);
    for over_frames in [false, true] {
        let (mut server, mut client, go_server, go_client) =
            session_by(&root, "a", "village", over_frames);
        go_server.set(true);
        for _ in 0..600 {
            if !all_named(server.world(), "Roof").is_empty() {
                break;
            }
            step(&mut server, &mut client, 1);
        }
        let theirs = all_named(server.world(), "Roof");
        assert_eq!(theirs.len(), 1, "the server's roof");
        server.world_mut().despawn(theirs[0]);
        step(&mut server, &mut client, 10);
        go_client.set(true);
        step_until(&mut server, &mut client, |c| {
            all_named(c.world(), "House").len() == 1
        });
        step(&mut server, &mut client, 60);

        assert_eq!(replicated(&client).len(), 1, "the house alone");
        assert!(all_named(client.world(), "Roof").is_empty(), "no roof");
    }
}

#[test]
fn a_restore_leaves_another_copy_of_the_prefab_as_the_game_made_it() {
    // The client changes first; while it waits for the server's house, the
    // game spawns a shed from the same prefab and takes its roof off. The
    // house coming back is synced; the shed is not.
    let root = scratch_root();
    let ids = house_ids();
    write_house(&root, ids, HouseHas::default());
    let village = SceneId::new();
    write_village(&root, village, ids, false);
    write_level(&root, "a", None);
    let (mut server, mut client, go_server, go_client) = session_loading(&root, "a", "village");
    go_client.set(true);
    step(&mut server, &mut client, 10);
    let shed = client
        .spawn(&house_path(), &Transform2D::default())
        .expect("spawns")
        .root()
        .expect("a root");
    let world = client.world_mut();
    world.insert(shed, Name::new("Shed"));
    let roof = fanalor_scene::hierarchy::children_of(world, shed)[0];
    fanalor_scene::hierarchy::despawn_recursive(world, roof);

    go_server.set(true);
    step_until(&mut server, &mut client, |c| {
        all_named(c.world(), "House").len() == 1 && !all_named(c.world(), "Roof").is_empty()
    });
    step(&mut server, &mut client, 10);

    assert_under_house(&client, "Roof", village);
    let world = client.world();
    assert!(
        fanalor_scene::hierarchy::children_of(world, shed).is_empty(),
        "the shed has no roof"
    );
    assert_eq!(world.get::<Name>(shed).map(Name::as_str), Some("Shed"));
}
