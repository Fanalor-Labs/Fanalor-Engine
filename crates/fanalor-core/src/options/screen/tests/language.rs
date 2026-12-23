//! The screen in the player's language: the engine's words looked up in
//! the game's tables, English where a table lacks one, and a row that
//! switches the language and keeps it.

use std::path::Path;

use fanalor_scene::{UiDropdown, UiHidden};

use super::*;

/// What a Spanish game's table says of the engine's words — some of them:
/// the rest stay English.
const SPANISH: &str = r#"(version: 2, strings: {
    "language.name": "Español",
    "options.windowed": "En ventana",
    "options.fullscreen": "Pantalla completa",
    "options.vsync_on": "Sincronía vertical: sí",
    "options.volume": "Volumen de {bus}: {percent} %",
    "options.bus.music": "música",
    "options.hud_size": "Interfaz al {percent} %",
    "options.action.jump": "Saltar",
    "options.waiting": "{action}: pulsa una tecla… (Esc cancela)",
    "key.space": "Espacio",
})"#;

/// An asset root holding the shipped screen, the default input map and
/// buses, and the tables `tables` names: `(language, file)`.
fn game(tables: &[(&str, &str)]) -> fanalor_testkit::Scratch {
    let root = fanalor_testkit::scratch_root();
    for asset in [
        crate::options::OPTIONS_PREFAB,
        "default.input.ron",
        "default.buses.ron",
    ] {
        fanalor_testkit::copy_workspace_asset(&root, asset);
    }
    let locale = root.join(fanalor_scene::locale::LOCALE_DIR);
    std::fs::create_dir_all(&locale).expect("the locale folder");
    for (language, table) in tables {
        std::fs::write(locale.join(format!("{language}.ron")), table).expect("the table");
    }
    root
}

/// The shipped screen opened in `language`, under the asset root `root`,
/// keeping its options in `saves`.
fn opened(root: &Path, saves: &Path, language: &str) -> Harness {
    harness_with(
        App::default().with_asset_root(root).with_language(language),
        saves,
    )
}

#[test]
fn the_engine_s_words_are_the_table_s_else_english() {
    let root = game(&[("es", SPANISH)]);
    let saves = fanalor_testkit::scratch_root();
    let mut h = opened(&root, &saves, "es");
    let world = h.session.world();
    assert_eq!(label(world, "VSync"), "Sincronía vertical: sí");
    assert_eq!(shown(world, "Display mode"), "En ventana");
    let modes = world
        .get::<UiDropdown>(named(world, "Display mode"))
        .map(|d| d.options.clone());
    assert_eq!(
        modes,
        Some(vec![
            "En ventana".to_owned(),
            "Pantalla completa".to_owned()
        ])
    );
    assert_eq!(label(world, "Volume: music"), "Volumen de música: 100 %");
    assert_eq!(
        label(world, "Volume: master"),
        "Volumen de Master: 100 %",
        "a bus the table does not name keeps its own name"
    );
    assert_eq!(label(world, "HUD size"), "Interfaz al 100 %");
    assert_eq!(
        label(world, "Binding: jump"),
        "Saltar: Espacio / Pad South",
        "a control the table does not name is in English"
    );

    press(&mut h, "VSync");
    assert_eq!(
        label(h.session.world(), "VSync"),
        "VSync: off",
        "a string the table lacks is the engine's English, not its key"
    );
    press(&mut h, "Controls tab");
    press(&mut h, "Binding: jump");
    assert_eq!(
        label(h.session.world(), "Binding: jump"),
        "Saltar: pulsa una tecla… (Esc cancela)"
    );
}

#[test]
fn the_language_row_lists_the_tables_switches_and_is_kept() {
    let english = r#"(version: 2, strings: {"language.name": "English"})"#;
    let root = game(&[("en", english), ("es", SPANISH)]);
    let saves = fanalor_testkit::scratch_root();
    let mut h = opened(&root, &saves, "en");
    let world = h.session.world();
    let row = named(world, "Language");
    assert!(world.get::<UiHidden>(row).is_none(), "two languages: shown");
    assert_eq!(
        world.get::<UiDropdown>(row).map(|d| d.options.clone()),
        Some(vec!["English".to_owned(), "Español".to_owned()])
    );
    assert_eq!(shown(world, "Language"), "English");
    assert_eq!(label(world, "VSync"), "VSync: on");

    choose(&mut h, "Language", 1);
    assert_eq!(h.session.locale().language(), "es");
    let world = h.session.world();
    assert_eq!(shown(world, "Language"), "Español");
    assert_eq!(label(world, "VSync"), "Sincronía vertical: sí");
    assert_eq!(
        shown(world, "Display mode"),
        "En ventana",
        "the lists are written again in the new language"
    );

    press(&mut h, "Back");
    let kept = Settings::load(&crate::Saves::in_dir(&saves))
        .expect("reads")
        .expect("kept");
    assert_eq!(kept.language.as_deref(), Some("es"));

    // The next run starts in English, and the kept options put Spanish back.
    let mut started = false;
    let app = App::default()
        .with_asset_root(&*root)
        .with_language("en")
        .with_save_dir(&*saves)
        .with_update(move |tick| {
            if !std::mem::replace(&mut started, true) {
                Settings::apply_saved(tick);
            }
        });
    let mut session = Headless::new(app);
    session.step(1, FRAME);
    assert_eq!(session.locale().language(), "es");
}

#[test]
fn the_language_row_is_hidden_with_one_language_or_none() {
    let scratch = fanalor_testkit::scratch_root();
    let h = harness(&scratch);
    let world = h.session.world();
    assert!(
        world.get::<UiHidden>(named(world, "Language")).is_some(),
        "the workspace's assets have no tables: nothing to choose"
    );

    let root = game(&[("es", SPANISH)]);
    let saves = fanalor_testkit::scratch_root();
    let h = opened(&root, &saves, "es");
    let world = h.session.world();
    assert!(world.get::<UiHidden>(named(world, "Language")).is_some());
}
