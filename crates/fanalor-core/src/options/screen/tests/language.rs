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
    game_with(tables, |prefab| prefab)
}

/// [`game`], its prefab as `edit` makes it of the shipped one: a game's
/// own copy.
pub(super) fn game_with(
    tables: &[(&str, &str)],
    edit: impl FnOnce(String) -> String,
) -> fanalor_testkit::Scratch {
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
    let prefab = root.join(crate::options::OPTIONS_PREFAB);
    let shipped = std::fs::read_to_string(&prefab).expect("the prefab reads");
    std::fs::write(&prefab, edit(shipped)).expect("the prefab writes");
    root
}

/// The shipped prefab's text with the entity whose id ends in `id` taken
/// out, or changed by `change`.
pub(super) fn entity_edited(prefab: &str, id: &str, change: impl FnOnce(&str) -> String) -> String {
    let start = prefab
        .find(&format!("id: \"01a2b000-0000-7000-8000-{id}\""))
        .and_then(|at| prefab[..at].rfind("        (\n"))
        .unwrap_or_else(|| panic!("no entity {id}"));
    let end = start + prefab[start..].find("\n        ),\n").expect("its end") + 12;
    format!(
        "{}{}{}",
        &prefab[..start],
        change(&prefab[start..end]),
        &prefab[end..]
    )
}

/// The shipped prefab's language row.
const LANGUAGE_ROW: &str = "000000000021";

/// The opened screen's warnings that `needle` is in.
fn warned(capture: &mut crate::logging::LogCapture, needle: &str) -> usize {
    capture
        .drain()
        .into_iter()
        .filter(|line| line.level == log::Level::Warn && line.message.contains(needle))
        .count()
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

#[test]
fn a_game_written_in_one_language_offers_it_beside_its_tables() {
    let root = game(&[("es", SPANISH)]);
    let saves = fanalor_testkit::scratch_root();
    let mut h = opened(&root, &saves, "en");
    let world = h.session.world();
    let row = named(world, "Language");
    assert!(world.get::<UiHidden>(row).is_none(), "English and Spanish");
    assert_eq!(
        world.get::<UiDropdown>(row).map(|d| d.options.clone()),
        Some(vec!["en".to_owned(), "Español".to_owned()]),
        "the starting language with no table, by its code"
    );
    choose(&mut h, "Language", 1);
    assert_eq!(h.session.locale().language(), "es");
    choose(&mut h, "Language", -1);
    assert_eq!(h.session.locale().language(), "en");
    assert_eq!(
        label(h.session.world(), "VSync"),
        "VSync: on",
        "English again"
    );
}

#[test]
fn a_copy_without_the_row_or_with_a_language_of_its_own_is_left_alone() {
    crate::logging::init(false);
    let mut capture = crate::logging::capture();
    let english = r#"(version: 2, strings: {"language.name": "English"})"#;
    let tables = [("en", english), ("es", SPANISH)];

    // A copy from before the row: two languages, and no warning.
    let root = game_with(&tables, |prefab| {
        entity_edited(&prefab, LANGUAGE_ROW, |_| String::new())
    });
    let saves = fanalor_testkit::scratch_root();
    let h = opened(&root, &saves, "en");
    assert!(h.screen.borrow().is_some(), "opened without a row");
    assert_eq!(warned(&mut capture, "part named \"Language\""), 0);

    // A label of the game's own called Language, from before there was a
    // row: one language, so a row would be hidden; the label is not.
    let root = game_with(&tables[1..], |prefab| {
        entity_edited(&prefab, LANGUAGE_ROW, |entity| {
            entity
                .lines()
                .filter(|line| !line.contains("\"UiDropdown\""))
                .map(|line| line.replace("content:\"\"", "content:\"Mine\""))
                .collect::<Vec<_>>()
                .join("\n")
                + "\n"
        })
    });
    let h = opened(&root, &saves, "es");
    let world = h.session.world();
    let mine = named(world, "Language");
    assert!(
        world.get::<UiHidden>(mine).is_none(),
        "not the engine's row"
    );
    assert_eq!(shown(world, "Language"), "Mine");
}

#[test]
fn a_language_switched_to_with_no_table_is_not_offered() {
    // A game in Spanish that switched to French, which has no table: the
    // row offers Spanish alone, so it is hidden — choosing French back
    // would show keys.
    let root = game(&[("es", SPANISH)]);
    let saves = fanalor_testkit::scratch_root();
    let mut opened = None;
    let app = App::default()
        .with_asset_root(&*root)
        .with_language("es")
        .with_save_dir(&*saves)
        .with_update(move |tick| {
            if opened.is_none() {
                tick.locale.set_language("fr");
                opened = Some(OptionsScreen::open(tick, &OptionsConfig::default()).expect("opens"));
            }
        });
    let mut session = Headless::new(app).with_screen(Vec2::new(1280.0, 720.0));
    session.step(2, FRAME);
    let world = session.world();
    let row = named(world, "Language");
    assert_eq!(
        world.get::<UiDropdown>(row).map(|d| d.options.clone()),
        Some(vec!["Español".to_owned()])
    );
    assert!(world.get::<UiHidden>(row).is_some());
}
