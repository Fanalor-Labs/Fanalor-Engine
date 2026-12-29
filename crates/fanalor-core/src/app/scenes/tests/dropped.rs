//! A load given up half way — a change replaced by another, a region let go
//! of — whose persistent instances stay: whole, though the load never got to
//! bring them in step with their prefabs.

use std::cell::RefCell;

use fanalor_render::glam::Vec2;
use fanalor_scene::{PrefabInstance, PrefabPart, Region, Sprite2D, StreamingAnchor, WorldRegions};

use super::instances::{colors, painted, record, write, write_sign, FILE, OLD, PLAYED};
use super::*;

/// A root with `scenes/<level>.ron`: a persistent instance of the sign's
/// prefab for each of `signs`, saved as its root alone when it was [`OLD`],
/// with a pin of its own under it; and `scenes/next.ron`, of one entity.
fn level(level: &str, signs: &[&str]) -> fanalor_testkit::Scratch {
    let root = scratch_root();
    write_sign(&root, FILE);
    let mut world = World::new();
    for name in signs {
        let sign = named(&mut world, name);
        world.insert(sign, Transform2D::default());
        world.insert(sign, Sprite2D::new(OLD));
        world.insert(sign, Persistent);
        world.insert(sign, PrefabInstance::new(path("sign.prefab.ron")));
        let mut part = PrefabPart::new(record(1));
        part.overridden.insert(Name::NAME.to_owned());
        part.overridden.insert(Persistent::NAME.to_owned());
        world.insert(sign, part);
        let pin = named(&mut world, &format!("{name} pin"));
        world.insert(pin, Transform2D::default());
        hierarchy::set_parent(&mut world, pin, sign).expect("a plain link");
    }
    write(&root, &format!("scenes/{level}.ron"), &world);
    let mut next = World::new();
    named(&mut next, "next");
    write(&root, "scenes/next.ron", &next);
    root
}

/// Something asked of a tick.
type Ask = fn(&mut crate::Tick<'_>);

/// What the tick is to ask for on its next frame.
type Next = Rc<RefCell<Option<Ask>>>;

/// An app under `root` that loads one unit a frame, and asks for what
/// [`Next`] holds.
fn slow_app(root: &Path) -> (App, Next) {
    let next = Next::default();
    let asked = next.clone();
    let app = App::default()
        .with_asset_root(root)
        .with_simulation()
        .with_load_budget(std::time::Duration::ZERO)
        .with_update(move |tick| {
            if let Some(ask) = asked.borrow_mut().take() {
                ask(tick);
            }
        });
    (app, next)
}

/// Runs frames until `done`.
fn until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    for _ in 0..5000 {
        if done(app) {
            return;
        }
        app.advance(FRAME);
        std::thread::sleep(std::time::Duration::from_micros(200));
    }
    panic!("never {what}: {:?}", names(&app.world));
}

fn has(app: &App, name: &str) -> bool {
    names(&app.world).iter().any(|there| there == name)
}

/// The ways one scene follows another.
const FOLLOWED: [(&str, Ask); 2] = [
    ("load_scene", |tick| {
        tick.load_scene(&path("scenes/next.ron"))
    }),
    ("change_scene", |tick| {
        tick.change_scene(&path("scenes/next.ron"), None);
    }),
];

#[test]
fn a_persistent_instance_of_a_change_given_up_half_way_is_whole() {
    for (what, followed) in FOLLOWED {
        let root = level("level", &["sign"]);
        let (mut app, next) = slow_app(&root);
        app.change_scene(&path("scenes/level.ron"), None);
        until(&mut app, "spawned", |app| has(app, "sign pin"));
        assert!(!has(&app, "sign text"), "{what}: not in step yet");

        *next.borrow_mut() = Some(followed);
        until(&mut app, "followed", |app| has(app, "next"));

        assert_eq!(colors(&app.world), painted("sign", FILE), "{what}");
        assert!(has(&app, "sign pin"), "{what}: what the level hung on it");
    }
}

#[test]
fn one_brought_in_step_before_the_change_was_given_up_keeps_what_was_played() {
    for (what, followed) in FOLLOWED {
        let root = level("level", &["first", "second"]);
        let (mut app, next) = slow_app(&root);
        app.change_scene(&path("scenes/level.ron"), None);
        until(&mut app, "one in step", |app| colors(&app.world).len() > 2);
        let whole = colors(&app.world);
        assert_eq!(whole.len(), 3, "{what}: one of the two: {whole:?}");
        let texts: Vec<_> = app
            .world
            .query::<Name>()
            .filter(|(_, name)| name.as_str() == "sign text")
            .map(|(entity, _)| entity)
            .collect();
        app.world.get_mut::<Sprite2D>(texts[0]).expect("one").color = PLAYED;

        *next.borrow_mut() = Some(followed);
        until(&mut app, "followed", |app| has(app, "next"));

        let texts: Vec<_> = colors(&app.world)
            .into_iter()
            .filter(|(name, _)| name == "sign text")
            .map(|(_, color)| color)
            .collect();
        assert_eq!(texts.len(), 2, "{what}: both whole");
        assert!(texts.contains(&PLAYED), "{what}: as it was played");
        assert!(texts.contains(&FILE), "{what}: the other's as its file");
    }
}

/// What gives up a region still loading.
const LET_GO: [(&str, Ask); 4] = [
    ("stop_streaming", |tick| tick.stop_streaming()),
    ("the anchor gone", |tick| {
        for (_, at) in tick.world.query_mut::<Transform2D>() {
            at.translation = Vec2::splat(1000.0);
        }
    }),
    FOLLOWED[0],
    FOLLOWED[1],
];

#[test]
fn a_persistent_instance_of_a_region_let_go_while_it_loads_is_whole() {
    for (what, let_go) in LET_GO {
        let root = level("region", &["sign"]);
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
        let (mut app, next) = slow_app(&root);
        app.stream_world(&path("signs.world.ron"));
        let anchor = named(&mut app.world, "anchor");
        app.world.insert(anchor, Transform2D::default());
        app.world.insert(anchor, StreamingAnchor::default());
        until(&mut app, "spawned", |app| has(app, "sign pin"));
        assert!(!has(&app, "sign text"), "{what}: not in step yet");

        *next.borrow_mut() = Some(let_go);
        for _ in 0..200 {
            app.advance(FRAME);
            std::thread::sleep(std::time::Duration::from_micros(200));
        }

        assert_eq!(app.streaming().loaded, 0, "{what}");
        assert_eq!(colors(&app.world), painted("sign", FILE), "{what}");
        assert!(has(&app, "sign pin"), "{what}: what the region hung on it");
    }
}
