use std::path::Path;

use fanalor_ecs::World;
use fanalor_testkit::scratch_root;

use super::*;
use crate::Text;

fn write(root: &Path, language: &str, body: &str) {
    let dir = root.join(LOCALE_DIR);
    std::fs::create_dir_all(&dir).expect("the locale folder");
    std::fs::write(
        dir.join(format!("{language}.ron")),
        format!("(version: 1, strings: {{{body}}})"),
    )
    .expect("the table");
}

fn tables() -> fanalor_testkit::Scratch {
    let root = scratch_root();
    write(&root, "en", r#""greet": "Hello", "bye": "Goodbye""#);
    write(&root, "es", r#""greet": "Hola""#);
    root
}

#[test]
fn a_version_2_table_names_its_fonts_and_a_version_1_names_none() {
    let root = tables();
    std::fs::write(
        root.join(LOCALE_DIR).join("ar.ron"),
        r#"(version: 2, fonts: ["fonts/NotoSansArabic-Regular.ttf"], strings: {"greet": "مرحبا"})"#,
    )
    .expect("the table");
    let mut locale = Locale::open(&root, "en");
    assert!(locale.fonts().is_empty(), "version 1: no fonts");
    assert!(locale.set_language("ar"));
    assert_eq!(locale.text("greet"), "مرحبا");
    assert_eq!(
        locale.fonts(),
        [AssetPath::new("fonts/NotoSansArabic-Regular.ttf").expect("a path")]
    );
    assert!(locale.set_language("en"));
    assert!(
        locale.fonts().is_empty(),
        "a switch drops the last table's fonts"
    );
}

#[test]
fn applied_fonts_become_the_fallback_chain() {
    let root = tables();
    std::fs::write(
        root.join(LOCALE_DIR).join("ar.ron"),
        r#"(version: 2, fonts: ["fonts/NotoSansArabic-Regular.ttf"])"#,
    )
    .expect("the table");
    fanalor_testkit::copy_workspace_asset(&root, fanalor_testkit::NOTO_ARABIC);
    let mut fonts = Fonts::new(&root);
    let locale = Locale::open(&root, "ar");
    locale.apply_fonts(&mut fonts);
    assert_eq!(fonts.fallbacks().len(), 1);
    let arabic = fonts
        .by_path_handle(&AssetPath::new(fanalor_testkit::NOTO_ARABIC).expect("a path"))
        .expect("loaded");
    assert_eq!(
        fonts.chain(fonts.default_font()),
        vec![fonts.default_font(), arabic]
    );
}

#[test]
fn a_key_reads_in_the_current_language() {
    let root = tables();
    let mut locale = Locale::open(&root, "en");
    assert_eq!(locale.text("greet"), "Hello");
    assert!(locale.set_language("es"));
    assert_eq!(locale.language(), "es");
    assert_eq!(locale.text("greet"), "Hola");
}

#[test]
fn a_missing_string_shows_its_key() {
    let root = tables();
    let locale = Locale::open(&root, "es");
    assert_eq!(locale.text("bye"), "bye");
    assert_eq!(locale.text("bye"), "bye", "and again, warned once");
    assert!(locale.missing.borrow().contains("bye"));
}

#[test]
fn a_language_with_no_table_shows_keys_and_says_so() {
    let root = tables();
    let mut locale = Locale::open(&root, "en");
    assert!(!locale.set_language("fr"));
    assert_eq!(locale.language(), "fr");
    assert_eq!(locale.text("greet"), "greet");
    assert!(!locale.set_language("../etc"), "no file has that name");
}

#[test]
fn keyed_texts_follow_the_language_and_plain_ones_stay() {
    let root = tables();
    let mut locale = Locale::open(&root, "en");
    let mut world = World::new();
    let keyed = world.spawn();
    world.insert(
        keyed,
        Text {
            key: Some("greet".to_owned()),
            ..Text::new("")
        },
    );
    let plain = world.spawn();
    world.insert(plain, Text::new("Score"));
    locale.localize(&mut world);
    assert_eq!(world.get::<Text>(keyed).expect("text").content, "Hello");
    locale.set_language("es");
    locale.localize(&mut world);
    assert_eq!(world.get::<Text>(keyed).expect("text").content, "Hola");
    assert_eq!(world.get::<Text>(plain).expect("text").content, "Score");
}

#[test]
fn a_saved_table_is_read_again() {
    let root = tables();
    let mut locale = Locale::open(&root, "es");
    write(&root, "es", r#""greet": "Buenas""#);
    let other = AssetPath::new("locale/en.ron").expect("a path");
    assert!(!locale.reload(&other), "not the current table");
    let path = table_path("es").expect("a path");
    assert!(locale.reload(&path));
    assert_eq!(locale.text("greet"), "Buenas");
}

#[test]
fn a_newer_table_is_refused() {
    assert!(matches!(
        StringTable::parse("(version: 9, strings: {})"),
        Err(TableError::Version(9))
    ));
}

#[test]
fn only_the_starting_language_of_an_untranslated_game_is_no_news() {
    assert!(
        !missing_table_is_a_failure(false, false),
        "a sample's start"
    );
    assert!(
        missing_table_is_a_failure(false, true),
        "a translated game starting in a language it has no table for"
    );
    assert!(
        missing_table_is_a_failure(true, false),
        "a language the game chose"
    );
    assert!(missing_table_is_a_failure(true, true));

    // Which one a locale is: chosen once the game sets a language.
    let root = scratch_root();
    let mut locale = Locale::open(&root, "en");
    assert!(!locale.chosen);
    assert!(!locale.set_language("fr"), "no table");
    assert!(locale.chosen);
}

#[test]
fn text_or_falls_back_to_the_words_given_without_a_warning() {
    let root = tables();
    let mut locale = Locale::open(&root, "es");
    assert_eq!(locale.text_or("greet", "Hello"), "Hola");
    assert_eq!(locale.text_or("options.windowed", "Windowed"), "Windowed");
    assert!(
        locale.missing.borrow().is_empty(),
        "an engine key left untranslated is not warned about"
    );
    assert!(!locale.set_language("fr"));
    assert_eq!(locale.text_or("greet", "Hello"), "Hello", "no table at all");
}

#[test]
fn the_languages_are_the_tables_each_named_in_its_own_words() {
    let root = tables();
    write(
        &root,
        "pt-BR",
        r#""language.name": "Português (Brasil)", "greet": "Olá""#,
    );
    std::fs::write(root.join(LOCALE_DIR).join("notes.txt"), "").expect("a stray file");
    std::fs::write(root.join(LOCALE_DIR).join("bad name.ron"), "").expect("a stray table");
    let locale = Locale::open(&root, "en");
    assert_eq!(locale.languages(), ["en", "es", "pt-BR"]);
    assert_eq!(locale.name_of("pt-BR"), "Português (Brasil)");
    assert_eq!(
        locale.name_of("es"),
        "es",
        "a table that does not name itself"
    );
    assert_eq!(locale.name_of("en"), "en");
    assert_eq!(locale.name_of("fr"), "fr", "no table");
    let brazil = Locale::open(&root, "pt-BR");
    assert_eq!(
        brazil.name_of("pt-BR"),
        "Português (Brasil)",
        "the current one"
    );

    let bare = scratch_root();
    assert!(
        Locale::open(&bare, "en").languages().is_empty(),
        "no locale folder"
    );
    assert!(Locale::default().languages().is_empty(), "no asset root");
}

#[test]
fn switching_back_to_the_starting_language_is_no_choice() {
    let root = tables();
    std::fs::remove_file(root.join(LOCALE_DIR).join("en.ron")).expect("removed");
    let mut locale = Locale::open(&root, "en");
    assert_eq!(locale.starting_language(), "en");
    assert!(locale.set_language("es"));
    assert!(locale.chosen, "another language is chosen");
    assert!(!locale.set_language("en"), "still no table");
    assert!(
        !locale.chosen,
        "back to the start: said as the start said it, not as a failure"
    );
    assert_eq!(locale.starting_language(), "en", "a switch keeps it");
}
