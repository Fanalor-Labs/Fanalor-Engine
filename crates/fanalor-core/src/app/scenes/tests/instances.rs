//! Which prefab instances a scene brings in step: its own, and no other —
//! what a game changed on one that was there already is left as it is.

use fanalor_render::glam::Vec2;
use fanalor_scene::{PrefabInstance, PrefabPart, Region, Sprite2D, StreamingAnchor, WorldRegions};

use super::*;

pub(super) const FILE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
pub(super) const OLD: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
pub(super) const PLAYED: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

pub(super) fn record(last: u32) -> SceneId {
    let raw = format!("019fe500-0000-7000-8000-0000000000{last:02}");
    SceneId(raw.parse().expect("a uuid"))
}

pub(super) fn write(root: &Path, name: &str, world: &World) {
    let registry = ComponentRegistry::with_defaults();
    let file = fanalor_scene::format::to_scene_file(world, &registry).expect("saves");
    let full = root.join(name);
    std::fs::create_dir_all(full.parent().expect("a parent")).expect("dir");
    fanalor_scene::format::write(&file, &full).expect("writes");
}

/// A sign and its text under it, both of `color`, under `ids`.
fn sign(world: &mut World, name: &str, color: [f32; 4], ids: [SceneId; 2]) -> [Entity; 2] {
    let parts = [name.to_owned(), format!("{name} text")].map(|name| named(world, &name));
    for (part, id) in parts.into_iter().zip(ids) {
        world.insert(part, id);
        world.insert(part, Transform2D::default());
        world.insert(part, Sprite2D::new(color));
    }
    hierarchy::set_parent(world, parts[1], parts[0]).expect("a plain link");
    parts
}

/// Writes the sign's prefab, of `color`, under the same records each time.
pub(super) fn write_sign(root: &Path, color: [f32; 4]) {
    let mut file = World::new();
    sign(&mut file, "sign", color, [record(1), record(2)]);
    write(root, "sign.prefab.ron", &file);
}

/// A root with the sign's prefab, and `scenes/<name>.ron` of one instance
/// of it saved when it was [`OLD`], for each of `levels`.
fn signs(levels: &[&str]) -> fanalor_testkit::Scratch {
    let root = scratch_root();
    write_sign(&root, FILE);
    for name in levels {
        let mut level = World::new();
        let parts = sign(&mut level, name, OLD, [SceneId::new(), SceneId::new()]);
        for (id, part) in [1, 2].into_iter().zip(parts) {
            let mut link = PrefabPart::new(record(id));
            // What tells it from the others: its own.
            link.overridden.insert(Name::NAME.to_owned());
            level.insert(part, link);
        }
        let link = PrefabInstance::new(path("sign.prefab.ron"));
        level.insert(parts[0], link);
        write(&root, &format!("scenes/{name}.ron"), &level);
    }
    root
}

/// Every sprite's colour by its entity's name, in name order.
pub(super) fn colors(world: &World) -> Vec<(String, [f32; 4])> {
    let mut colors: Vec<_> = world
        .query::<Sprite2D>()
        .map(|(entity, sprite)| {
            let name = world.get::<Name>(entity).expect("a name");
            (name.as_str().to_owned(), sprite.color)
        })
        .collect();
    colors.sort_by(|a, b| a.0.cmp(&b.0));
    colors
}

/// Spawns the sign and paints both its parts, as a game does the ones it
/// writes on: the root answered, named `name`.
fn played(app: &mut App, name: &str) -> Entity {
    let spawned = app
        .spawn(&path("sign.prefab.ron"), Transform2D::default())
        .expect("spawns");
    let root = spawned.root().expect("a root");
    for part in spawned.entities {
        app.world.get_mut::<Sprite2D>(part).expect("one").color = PLAYED;
        let name = if part == root {
            name.to_owned()
        } else {
            format!("{name} text")
        };
        app.world.insert(part, Name::new(name));
    }
    root
}

/// Names and colours of a sign.
pub(super) fn painted(name: &str, color: [f32; 4]) -> [(String, [f32; 4]); 2] {
    [name.to_owned(), format!("{name} text")].map(|name| (name, color))
}

/// Runs frames until nothing is loading.
fn settle(app: &mut App) {
    for _ in 0..2000 {
        app.advance(FRAME);
        if app.scene_change().is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("the change never ended");
}

/// What a game asks for, by name.
type Ask = (&'static str, fn(&mut crate::Tick<'_>), bool);

#[test]
fn what_a_game_changed_on_a_persistent_instance_outlives_a_scene_change() {
    let asks: [Ask; 3] = [
        (
            "load_scene",
            |tick| tick.load_scene(&path("scenes/level.ron")),
            true,
        ),
        (
            "change_scene",
            |tick| tick.change_scene(&path("scenes/level.ron"), Some(&path("sign.prefab.ron"))),
            true,
        ),
        ("stop_streaming", |tick| tick.stop_streaming(), false),
    ];
    for (what, ask, arrives) in asks {
        let root = signs(&["level"]);
        let mut app = app_doing(&root, ask);
        let hud = played(&mut app, "hud");
        app.world.insert(hud, Persistent);
        // One carried by a persistent entity that is no instance.
        let carrier = named(&mut app.world, "carrier");
        app.world.insert(carrier, Persistent);
        app.world.insert(carrier, Transform2D::default());
        let badge = played(&mut app, "badge");
        hierarchy::set_parent(&mut app.world, badge, carrier).expect("a plain link");

        settle(&mut app);

        let mut expected = Vec::from(painted("badge", PLAYED));
        expected.extend(painted("hud", PLAYED));
        if arrives {
            // The level's own, saved with an older copy, is in step.
            expected.extend(painted("level", FILE));
        }
        let names: Vec<_> = expected.iter().map(|(name, _)| name.clone()).collect();
        let mut found = colors(&app.world);
        found.retain(|(name, _)| names.contains(name));
        assert_eq!(found, expected, "{what}");
    }
}

#[test]
fn a_scene_loaded_beside_or_let_go_leaves_the_current_one_as_it_was_played() {
    let root = signs(&["level", "beside"]);
    let load = Rc::new(Cell::new(None));
    let frame = Cell::new(0);
    let mut app = App::default()
        .with_asset_root(&root)
        .with_simulation()
        .with_update(move |tick| {
            frame.set(frame.get() + 1);
            match frame.get() {
                2 => load.set(Some(tick.add_scene(&path("scenes/beside.ron")))),
                3 => tick.unload_scene(load.get().expect("asked")),
                _ => {}
            }
        });
    app.load_scene(&path("scenes/level.ron"));
    app.advance(FRAME);
    assert_eq!(
        colors(&app.world),
        painted("level", FILE),
        "the first scene"
    );
    for (_, sprite) in app.world.query_mut::<Sprite2D>() {
        sprite.color = PLAYED;
    }

    app.advance(FRAME);
    let mut both = Vec::from(painted("beside", FILE));
    both.extend(painted("level", PLAYED));
    assert_eq!(colors(&app.world), both);

    app.advance(FRAME);
    assert_eq!(colors(&app.world), painted("level", PLAYED), "let go");
}

#[test]
fn a_streamed_region_leaves_what_was_there_as_it_was_played() {
    let root = signs(&["region"]);
    let regions = WorldRegions {
        regions: vec![Region {
            scene: path("scenes/region.ron"),
            min: Vec2::splat(-5.0),
            max: Vec2::splat(5.0),
        }],
        ..WorldRegions::default()
    };
    let text = regions.to_ron().expect("serialises");
    std::fs::write(root.join("signs.world.ron"), text).expect("writes");
    let mut app = app_doing(&root, |tick| tick.stream_world(&path("signs.world.ron")));
    played(&mut app, "hud");
    let camera = app.world.spawn();
    app.world.insert(camera, Transform2D::default());
    app.world.insert(camera, StreamingAnchor::default());
    for _ in 0..2000 {
        app.advance(FRAME);
        if app.streaming().loaded == 1 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let mut expected = Vec::from(painted("hud", PLAYED));
    expected.extend(painted("region", FILE));
    assert_eq!(colors(&app.world), expected);
}

#[test]
fn a_prefab_saved_while_playing_reaches_a_changed_persistent_instance() {
    // Not a scene's doing: the file changed, and its author wants to see it
    // on what is on screen. What the game changed since goes with it.
    let root = signs(&["level"]);
    let mut app = app_doing(&root, |tick| tick.load_scene(&path("scenes/level.ron")));
    let hud = played(&mut app, "hud");
    app.world.insert(hud, Persistent);
    app.advance(FRAME);
    write_sign(&root, OLD);

    assert!(app.reload_prefab(&path("sign.prefab.ron")));

    assert!(colors(&app.world).iter().all(|(_, color)| *color == OLD));
}
