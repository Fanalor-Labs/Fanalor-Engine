//! The platformer loaded as the editor loads it: from its `cdylib`, checked
//! by its stamp, its components registered through the library and its game
//! played from it.
//!
//! The library is the one cargo built for this very test run, so it was
//! compiled with exactly the features the test was — which is why this
//! crate has no dev-dependencies.

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_core::game::built::open_built;
use fanalor_core::game::library::GameLibrary;
use fanalor_core::{App, Headless};
use fanalor_scene::{ComponentRegistry, Text};
use platformer::FIRST_LEVEL;

const FRAME: f32 = 1.0 / 60.0;

/// The library cargo built for this run, opened as the editor opens it:
/// of the copies cargo has left (one per feature set it built the game
/// with), the newest this build's stamp accepts.
fn built_library() -> GameLibrary {
    open_built(Path::new(env!("CARGO_BIN_EXE_platformer")), "platformer")
        .unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn the_library_is_accepted_and_registers_the_games_components() {
    let library = built_library();
    let mut registry = ComponentRegistry::with_defaults();
    library.register(&mut registry);

    for name in [
        "Walker",
        "WalkerMotion",
        "Coin",
        "Goal",
        "CoinCounter",
        "SaveButton",
        "FullscreenButton",
    ] {
        assert!(registry.names().any(|n| n == name), "{name} registered");
    }
}

/// Two loads of one library register the same components under stamps
/// of their own: the stamp is what the prefab store renews its copy of the
/// registry by, and a copy kept past a reload calls into the unloaded
/// library (#246). Each load is a fresh copy of the library, with fresh
/// copies of the engine's statics linked into it.
#[test]
fn a_reloaded_library_s_registry_is_told_from_the_old_one_s() {
    let first = built_library();
    let second = built_library();
    let mut before = ComponentRegistry::with_defaults();
    first.register(&mut before);
    let mut after = ComponentRegistry::with_defaults();
    second.register(&mut after);

    assert!(
        before.names().eq(after.names()),
        "the same components, by name"
    );
    assert_ne!(
        before.stamp(),
        after.stamp(),
        "a store holding the first would keep it"
    );
}

/// A variant of the coin prefab, holding the game's own `Coin`: reading
/// it, the prefab store spawns its instance of the coin through the
/// store's copy of the registry, so through the game's functions.
const BIG_COIN: &str = r#"(
    version: 3,
    entities: [
        (
            id: "01a1f5b1-726a-7791-a142-4a5ac78260aa",
            components: {
                "Coin": (value:5),
                "Name": "big coin",
                "PrefabInstance": (source:Path("prefabs/coin.ron")),
                "PrefabPart": (record:"01a1f5b1-726a-7791-a142-4a5ac7826038"),
                "Transform2D": (translation:(0.0,0.0),rotation:0.0,scale:(0.8,0.8)),
            },
        ),
    ],
)"#;

/// A folder of its own under the temporary folder, removed when this
/// drops — a failed assertion included. By hand rather than
/// `fanalor_testkit::scratch_root`: this crate has no dev-dependencies, so
/// the library a test loads is built with the engine features it is
/// (`Cargo.toml`).
struct Scratch(std::path::PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An asset root of its own holding the coin prefab and [`BIG_COIN`].
fn coin_assets() -> Scratch {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let root = Scratch(
        std::env::temp_dir().join(format!("fanalor-plugin-{}-{nanos}", std::process::id())),
    );
    let prefabs = root.0.join("prefabs");
    std::fs::create_dir_all(&prefabs).expect("a scratch folder");
    let coin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/prefabs/coin.ron");
    std::fs::copy(coin, prefabs.join("coin.ron")).expect("the coin prefab");
    std::fs::write(prefabs.join("big_coin.ron"), BIG_COIN).expect("the variant");
    root
}

/// The same library swapped in twice through the headless swap, the first
/// closed, then a prefab holding the game's component read for the first
/// time: the store reads it through the second library's functions, never
/// the first's (#246).
#[test]
fn a_game_prefab_read_after_a_reload_reads_through_the_new_library() {
    let root = coin_assets();
    let first = built_library();
    let app = App::default()
        .with_asset_root(root.0.clone())
        .with_game(first.new_game());
    let mut session = Headless::new(app);
    let at = fanalor_scene::Transform2D::default();
    session
        .spawn(&AssetPath::new("prefabs/coin.ron").expect("a path"), &at)
        .expect("the coin spawns through the first library");

    let second = built_library();
    session
        .swap_game(&second)
        .expect("the world reads through the second library");
    // SAFETY: the swap rebuilt the world, the registry and the prefab
    // store's copy of it through the second library, and dropped the
    // first's game.
    unsafe { first.close() };

    let big = session
        .spawn(
            &AssetPath::new("prefabs/big_coin.ron").expect("a path"),
            &at,
        )
        .expect("the variant reads");
    let id = *session
        .world()
        .get::<fanalor_scene::SceneId>(big.entities[0])
        .expect("spawned with an id");
    let ron = session.entity_ron(id).expect("a record");
    assert!(ron.contains("Coin"), "{ron}");
}

#[test]
fn the_game_from_the_library_takes_a_coin() {
    let library = built_library();
    let mut app = App::default().with_game(library.new_game());
    app.gravity = fanalor_render::glam::Vec2::new(0.0, -9.81);
    let mut session = Headless::open(app, &AssetPath::new(FIRST_LEVEL).expect("a path"))
        .expect("the level loads");

    session.step(30, FRAME);
    session.press("move_right");
    session.step(150, FRAME);

    // The counter is found by the library's `CoinCounter`, whose `TypeId`
    // is the library's own: the host reads the text it wrote.
    let texts: Vec<String> = session
        .world()
        .query::<Text>()
        .map(|(_, text)| text.content.clone())
        .collect();
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with("Coins 1 / 3") || t.starts_with("Coins 2 / 3")),
        "{texts:?}"
    );
}

#[test]
fn reloading_the_library_mid_play_keeps_the_world_and_the_count() {
    let first = built_library();
    let mut app = App::default().with_game(first.new_game());
    app.gravity = fanalor_render::glam::Vec2::new(0.0, -9.81);
    let mut session = Headless::open(app, &AssetPath::new(FIRST_LEVEL).expect("a path"))
        .expect("the level loads");
    session.step(30, FRAME);
    session.press("move_right");
    let mut frames = 0;
    while !counter_reads(&session, "Coins 1 / 3") && frames < 240 {
        session.step(1, FRAME);
        frames += 1;
    }
    assert!(
        counter_reads(&session, "Coins 1 / 3"),
        "took the first coin"
    );
    let walker_before = walker_x(&session);

    // A second load of the library is a fresh copy: what a rebuild gives.
    let second = built_library();
    session
        .swap_game(&second)
        .expect("the scene reads through the new library");
    // SAFETY: the swap rebuilt the world and the registry through the
    // second library and dropped the first's game.
    unsafe { first.close() };

    assert!(
        (walker_x(&session) - walker_before).abs() < 1e-4,
        "the walker stayed put"
    );
    assert!(
        counter_reads(&session, "Coins 1 / 3"),
        "the count lived through it"
    );
    // The new game's turns move the walker on: up to the ledge's foot.
    session.press("move_right");
    session.step(60, FRAME);
    assert!(
        walker_x(&session) > walker_before + 0.5,
        "the new code walks it: {} from {walker_before}",
        walker_x(&session)
    );
}

fn counter_reads(session: &Headless, words: &str) -> bool {
    session
        .world()
        .query::<Text>()
        .any(|(_, text)| text.content == words)
}

fn walker_x(session: &Headless) -> f32 {
    let named = |name: &str| {
        session
            .world()
            .query::<fanalor_scene::Name>()
            .find(|(_, n)| n.as_str() == name)
            .map(|(e, _)| e)
    };
    let walker = named("Walker").expect("the level has a walker");
    session
        .world()
        .get::<fanalor_scene::Transform2D>(walker)
        .expect("placed")
        .translation
        .x
}
