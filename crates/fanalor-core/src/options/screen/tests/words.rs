//! The prefab's own words — title, tabs, buttons, tooltips — in the game's
//! language, the prefab's own where the table has none, and a text with a
//! key of its own left to the locale.

use fanalor_scene::{Text, UiTooltip};

use super::language::{entity_edited, game_with};
use super::*;

const SPANISH: &str = r#"(version: 2, strings: {
    "language.name": "Español",
    "options.title": "Opciones",
    "options.tab.audio": "Sonido",
    "options.tip.back": "Guarda los cambios y cierra",
    "options.tip.volume": "Arrastra, o usa izquierda y derecha",
    "options.back": "Atrás",
    "game.reset": "Restablecer",
})"#;

const ENGLISH: &str =
    r#"(version: 2, strings: {"language.name": "English", "game.reset": "Reset"})"#;

fn text(world: &World, name: &str) -> String {
    world
        .get::<Text>(named(world, name))
        .map(|t| t.content.clone())
        .unwrap_or_else(|| panic!("{name:?} has no text"))
}

fn tip(world: &World, name: &str) -> String {
    world
        .get::<UiTooltip>(named(world, name))
        .map(|t| t.text.clone())
        .unwrap_or_else(|| panic!("{name:?} has no tooltip"))
}

#[test]
fn the_prefab_s_words_follow_the_language_else_stay_as_authored() {
    // The game's copy keys its Reset button itself.
    let root = game_with(&[("en", ENGLISH), ("es", SPANISH)], |prefab| {
        entity_edited(&prefab, "00000000001a", |entity| {
            entity.replace(
                "content:\"Reset controls\",",
                "content:\"Reset controls\",key:Some(\"game.reset\"),",
            )
        })
    });
    let saves = fanalor_testkit::scratch_root();
    let mut h = harness_with(
        App::default().with_asset_root(&*root).with_language("en"),
        &saves,
    );
    let world = h.session.world();
    assert_eq!(text(world, "Options title"), "Options", "as authored");
    assert_eq!(tip(world, "Back"), "Keeps the changes and closes");

    choose(&mut h, "Language", 1);
    let world = h.session.world();
    assert_eq!(h.session.locale().language(), "es");
    assert_eq!(text(world, "Options title"), "Opciones");
    assert_eq!(text(world, "Audio tab label"), "Sonido");
    assert_eq!(
        text(world, "Display tab label"),
        "Display",
        "one the table lacks stays as the prefab says"
    );
    assert_eq!(text(world, "Back label"), "Atrás");
    assert_eq!(tip(world, "Back"), "Guarda los cambios y cierra");
    assert_eq!(
        tip(world, "Volume: music"),
        "Arrastra, o usa izquierda y derecha",
        "every stamped row's tooltip"
    );
    assert_eq!(
        text(world, "Reset controls label"),
        "Restablecer",
        "a text with a key of its own is the locale's"
    );

    choose(&mut h, "Language", -1);
    let world = h.session.world();
    assert_eq!(text(world, "Options title"), "Options", "back as authored");
    assert_eq!(tip(world, "Back"), "Keeps the changes and closes");
    assert_eq!(text(world, "Reset controls label"), "Reset");
}
