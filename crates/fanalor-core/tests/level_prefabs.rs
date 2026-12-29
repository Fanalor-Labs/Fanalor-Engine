//! A client's level holds prefab instances the server replicates: set aside
//! until the server's copy of each arrives, dressed in the level's records,
//! which were brought in step with their prefabs before — once, and leaving
//! to the server what is the server's.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use fanalor_assets::AssetPath;
use fanalor_core::net::{MemoryNetwork, NetConfig};
use fanalor_core::replication::{Interest, NetOwner, ReplicationConfig};
use fanalor_core::{App, Game, Headless};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::{
    hierarchy, ComponentRegistry, Name, PrefabInstance, PrefabPart, Replicated, SceneId, Sprite2D,
    Transform2D,
};
use fanalor_testkit::{scratch_root, Scratch};
use serde::{Deserialize, Serialize};

const FRAME: f32 = 1.0 / 60.0;

/// A replicated component, for the server to change.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Health(u32);

struct Rules;

impl Game for Rules {
    fn register(&self, registry: &mut ComponentRegistry) {
        registry.register::<Health>("Health").replicated();
    }
}

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a path")
}

fn record(last: u32) -> SceneId {
    let raw = format!("019fe500-0000-7000-8000-0000000000{last:02}");
    SceneId(raw.parse().expect("a uuid"))
}

fn save(root: &Path, name: &str, world: &World) {
    let mut registry = ComponentRegistry::with_defaults();
    Rules.register(&mut registry);
    let file = root.join(name);
    std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
    fanalor_scene::format::save(world, &registry, &file).expect("written");
}

/// An entity named `name`, drawn at `order`, under `parent`.
fn part(world: &mut World, name: &str, order: i32, parent: Option<Entity>) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Name::new(name));
    world.insert(entity, Transform2D::default());
    world.insert(entity, Sprite2D::default().with_sort_order(order));
    if let Some(parent) = parent {
        hierarchy::set_parent(world, entity, parent).expect("a plain link");
    }
    entity
}

/// A coin's prefab — a glow that only draws, and a core and a gem the
/// server replicates — and the levels `scenes/first.ron`, of nothing, and
/// `scenes/next.ron`: the coin saved before its prefab had the glow and the
/// gem, and with the core drawn as it then was.
fn levels() -> Scratch {
    let root = scratch_root();
    let mut prefab = World::new();
    let coin = part(&mut prefab, "Coin", 3, None);
    let parts = [
        coin,
        part(&mut prefab, "Glow", 1, Some(coin)),
        part(&mut prefab, "Core", 4, Some(coin)),
        part(&mut prefab, "Gem", 5, Some(coin)),
    ];
    for (nth, entity) in (1..).zip(parts) {
        prefab.insert(entity, record(nth));
        if nth != 2 {
            prefab.insert(entity, Replicated::default());
            prefab.insert(entity, Health(10));
        }
        // A link holds its parent's id, which has just changed.
        if entity != coin {
            hierarchy::set_parent(&mut prefab, entity, coin).expect("a plain link");
        }
    }
    save(&root, "coin.prefab.ron", &prefab);

    let mut level = World::new();
    let coin = part(&mut level, "Coin", 7, None);
    let core = part(&mut level, "Core", 8, Some(coin));
    level.insert(coin, PrefabInstance::new(path("coin.prefab.ron")));
    let mut link = PrefabPart::new(record(1));
    link.overridden.insert(Sprite2D::NAME.to_owned());
    level.insert(coin, link);
    level.insert(core, PrefabPart::new(record(3)));
    for entity in [coin, core] {
        level.insert(entity, Replicated::default());
        level.insert(entity, Health(10));
    }
    save(&root, "scenes/next.ron", &level);
    let mut first = World::new();
    part(&mut first, "First", 0, None);
    save(&root, "scenes/first.ron", &first);
    root
}

/// A server and a client joined in the first level, and what sends each to
/// the next: over frames, or in one.
struct Session {
    server: Headless,
    client: Headless,
    go: [Rc<Cell<bool>>; 2],
}

impl Session {
    fn new(root: &Path, over_frames: bool, config: &ReplicationConfig) -> Self {
        let network = MemoryNetwork::new();
        let transport = network.endpoint();
        let address = transport.address();
        let go = [Rc::new(Cell::new(false)), Rc::new(Cell::new(false))];
        let [mut server, mut client] = go.clone().map(|go| {
            let mut app = App::default()
                .with_asset_root(root)
                .with_game(Rules)
                .with_replication(config.clone())
                .with_update(move |tick| {
                    let next = path("scenes/next.ron");
                    match go.replace(false) {
                        true if over_frames => tick.change_scene(&next, None),
                        true => tick.load_scene(&next),
                        false => {}
                    }
                });
            app.load_scene(&path("scenes/first.ron"));
            Headless::new(app)
        });
        server.net_mut().host_on(transport, NetConfig::default());
        client
            .net_mut()
            .join_on(network.endpoint(), address, NetConfig::default());
        let mut session = Self { server, client, go };
        session.step(90);
        assert!(session.client.net().local_id().is_some(), "joined");
        session
    }

    fn step(&mut self, frames: u32) {
        for _ in 0..frames {
            self.server.step(1, FRAME);
            self.client.step(1, FRAME);
            // The rest of a frame, in which the load pool reads.
            std::thread::sleep(Duration::from_micros(500));
        }
    }

    fn on_server<T: 'static>(&mut self, name: &str, value: T) {
        let entity = one(self.server.world(), name);
        self.server.world_mut().insert(entity, value);
    }
}

/// The one entity named `name`.
fn one(world: &World, name: &str) -> Entity {
    let found: Vec<Entity> = world
        .query::<Name>()
        .filter(|(_, n)| n.as_str() == name)
        .map(|(entity, _)| entity)
        .collect();
    assert_eq!(found.len(), 1, "{name}: {:?}", names(world));
    found[0]
}

fn names(world: &World) -> Vec<String> {
    let mut names: Vec<String> = world
        .query::<Name>()
        .map(|(_, name)| name.as_str().to_owned())
        .collect();
    names.sort();
    names
}

fn order(world: &World, name: &str) -> i32 {
    let sprite = world.get::<Sprite2D>(one(world, name));
    sprite.expect("a sprite").sort_order
}

#[test]
fn a_level_s_replicated_instance_arrives_in_step_with_its_prefab() {
    for over_frames in [false, true] {
        for [server_lead, client_lead] in [[30, 0], [0, 30]] {
            let what = format!("over frames {over_frames}, {server_lead}, {client_lead}");
            let root = levels();
            let mut session = Session::new(&root, over_frames, &ReplicationConfig::default());
            session.go[0].set(true);
            session.step(server_lead);
            if server_lead > 0 {
                // Said by the server before the client has the level.
                session.on_server("Coin", Health(3));
                session.on_server("Core", Health(2));
            }
            session.go[1].set(true);
            session.step(client_lead);
            session.step(120);

            let world = session.client.world();
            assert_eq!(names(world), ["Coin", "Core", "Gem", "Glow"], "{what}");
            let coin = one(world, "Coin");
            for name in ["Core", "Gem", "Glow"] {
                let parent = hierarchy::parent_of(world, one(world, name));
                assert_eq!(parent, Some(coin), "{what}: {name}");
            }
            assert_eq!(order(world, "Coin"), 7, "{what}: the level's own");
            assert_eq!(order(world, "Core"), 4, "{what}: as the file is now");
            if server_lead > 0 {
                assert_eq!(world.get::<Health>(coin), Some(&Health(3)), "{what}");
                let core = world.get::<Health>(one(world, "Core"));
                assert_eq!(core, Some(&Health(2)), "{what}");
            }

            // Every replicated one of them is the server's.
            for (nth, name) in (20..).zip(["Coin", "Core", "Gem"]) {
                session.on_server(name, Health(nth));
            }
            session.step(60);
            let world = session.client.world();
            for (nth, name) in (20..).zip(["Coin", "Core", "Gem"]) {
                let health = world.get::<Health>(one(world, name));
                assert_eq!(health, Some(&Health(nth)), "{what}: {name}");
            }
        }
    }
}

#[test]
fn one_back_in_interest_keeps_what_the_game_changed_on_it() {
    let root = levels();
    let config = ReplicationConfig::default().with_interest(Some(Interest::new(10.0)));
    let mut session = Session::new(&root, false, &config);
    session.go.iter().for_each(|go| go.set(true));
    session.step(60);
    let peer = session.client.net().local_id().expect("joined");
    let own = part(session.server.world_mut(), "Own", 0, None);
    let world = session.server.world_mut();
    world.insert(own, Replicated::default());
    world.insert(own, NetOwner(peer));
    session.step(60);
    let glow = one(session.client.world(), "Glow");
    let painted = Sprite2D::default().with_sort_order(99);
    session.client.world_mut().insert(glow, painted);

    let at = |x| Transform2D::from_translation(Vec2::new(x, 0.0));
    session.on_server("Coin", at(60.0));
    session.step(60);
    let there = names(session.client.world());
    assert!(!there.iter().any(|name| name == "Coin"), "{there:?}");
    session.on_server("Coin", at(1.0));
    session.step(90);

    assert_eq!(order(session.client.world(), "Glow"), 99);
    one(session.client.world(), "Coin");
    one(session.client.world(), "Core");
    one(session.client.world(), "Gem");
}
