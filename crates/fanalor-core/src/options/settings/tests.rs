//! The options file: version 2 round-trips; 0.5's version 1 pair reads as
//! one `Settings`, its second file removed only once a save succeeded; a
//! `ui.settings.ron` that will not read, or is stale, is not read.

mod apply;

use super::v1::UI_FILE;
use super::*;

/// 0.5's pair: the display and a volume, and the HUD size beside them.
const V1_OPTIONS: &str =
    "(version: 1, fullscreen: Borderless, vsync: false, volumes: {\"music\": 0.4})";
const V1_UI: &str = "(version: 1, scale: 1.25)";

#[test]
fn settings_round_trip_and_another_version_is_refused() {
    let scratch = fanalor_testkit::scratch_root();
    let saves = Saves::in_dir(&scratch);
    assert!(Settings::load(&saves).expect("reads").is_none());
    let mut settings = Settings {
        fullscreen: Fullscreen::Borderless,
        windowed_size: Some((1600, 900)),
        vsync: false,
        ui_scale: Some(0.75),
        ..Settings::default()
    };
    settings.volumes.insert("music".to_owned(), 0.4);
    settings.save(&saves).expect("saves");
    assert_eq!(
        Settings::load(&saves).expect("reads"),
        Some(settings.clone())
    );

    settings.version = 7;
    settings.save(&saves).expect("saves");
    assert!(matches!(
        Settings::load(&saves),
        Err(SettingsError::UnsupportedVersion(7))
    ));
}

#[test]
fn a_file_with_fields_missing_reads_with_their_defaults() {
    let scratch = fanalor_testkit::scratch_root();
    let saves = Saves::in_dir(&scratch);
    saves
        .write_text(OPTIONS_FILE, "(version: 2)")
        .expect("writes");
    let settings = Settings::load(&saves).expect("reads").expect("one");
    assert!(settings.vsync);
    assert_eq!(settings.volume("music"), 1.0);
    assert_eq!(settings.ui_scale, None, "the game's");
    assert_eq!(
        settings.language, None,
        "a file from before 0.6.2: the game's"
    );
}

#[test]
fn a_language_chosen_is_kept_and_none_is_not_written() {
    let scratch = fanalor_testkit::scratch_root();
    let saves = Saves::in_dir(&scratch);
    Settings::default().save(&saves).expect("saves");
    let text =
        std::fs::read_to_string(saves.path_of_file(OPTIONS_FILE).expect("a path")).expect("reads");
    assert!(
        !text.contains("language"),
        "none chosen, none written: {text}"
    );

    let settings = Settings {
        language: Some("pt-BR".to_owned()),
        ..Settings::default()
    };
    settings.save(&saves).expect("saves");
    let kept = Settings::load(&saves).expect("reads").expect("kept");
    assert_eq!(kept.language.as_deref(), Some("pt-BR"));
}

#[test]
fn a_version_1_pair_loads_as_one_and_its_save_is_version_2_alone() {
    let scratch = fanalor_testkit::scratch_root();
    let saves = Saves::in_dir(&scratch);
    saves.write_text(OPTIONS_FILE, V1_OPTIONS).expect("writes");
    saves.write_text(UI_FILE, V1_UI).expect("writes");

    let settings = Settings::load(&saves).expect("reads").expect("one");
    assert_eq!(settings.version, 2);
    assert_eq!(settings.fullscreen, Fullscreen::Borderless);
    assert!(!settings.vsync);
    assert_eq!(settings.volume("music"), 0.4);
    assert_eq!(settings.ui_scale, Some(1.25));
    assert_eq!(
        saves.read_text(UI_FILE).expect("reads").as_deref(),
        Some(V1_UI),
        "reading removes nothing"
    );

    settings.save(&saves).expect("saves");
    let text = saves.read_text(OPTIONS_FILE).expect("reads").expect("kept");
    assert!(text.contains("version: 2"), "{text}");
    assert!(text.contains("ui_scale: Some(1.25)"), "{text}");
    assert_eq!(saves.read_text(UI_FILE).expect("reads"), None, "gone");
    assert_eq!(
        Settings::load(&saves).expect("reads"),
        Some(settings),
        "the same four, from one file"
    );
}

#[test]
fn a_save_that_fails_leaves_both_files_byte_for_byte() {
    let scratch = fanalor_testkit::scratch_root();
    let saves = Saves::in_dir(&scratch);
    saves.write_text(OPTIONS_FILE, V1_OPTIONS).expect("writes");
    saves.write_text(UI_FILE, V1_UI).expect("writes");
    let options = std::fs::read(scratch.join(OPTIONS_FILE)).expect("reads");
    let ui = std::fs::read(scratch.join(UI_FILE)).expect("reads");
    // The write goes through `options.settings.ron.tmp`: a folder there
    // fails it, as a full disk would — whoever runs the test.
    std::fs::create_dir(scratch.join(format!("{OPTIONS_FILE}.tmp"))).expect("blocks");

    let settings = Settings::load(&saves).expect("reads").expect("one");
    assert!(settings.save(&saves).is_err(), "the write fails");
    assert_eq!(
        std::fs::read(scratch.join(OPTIONS_FILE)).expect("reads"),
        options
    );
    assert_eq!(std::fs::read(scratch.join(UI_FILE)).expect("reads"), ui);
}

#[test]
fn a_version_1_file_alone_loads_with_no_scale_of_its_own() {
    let scratch = fanalor_testkit::scratch_root();
    let saves = Saves::in_dir(&scratch);
    saves.write_text(OPTIONS_FILE, V1_OPTIONS).expect("writes");
    let settings = Settings::load(&saves).expect("reads").expect("one");
    assert_eq!(settings.version, 2);
    assert_eq!(settings.fullscreen, Fullscreen::Borderless);
    assert_eq!(settings.ui_scale, None, "the game's");
}

/// The lines logged since `capture` last read that mention `dir`.
fn said_about(capture: &mut crate::logging::LogCapture, dir: &std::path::Path) -> Vec<String> {
    let dir = dir.display().to_string();
    capture
        .drain()
        .into_iter()
        .filter(|line| line.message.contains(&dir))
        .map(|line| line.message)
        .collect()
}

#[test]
fn a_ui_file_that_will_not_read_beside_a_version_1_file_is_said_and_none() {
    crate::logging::init(false);
    let mut capture = crate::logging::capture();
    for ui in ["(version: 1, scale: \"big\")", "(version: 7, scale: 1.25)"] {
        let scratch = fanalor_testkit::scratch_root();
        let saves = Saves::in_dir(&scratch);
        saves.write_text(OPTIONS_FILE, V1_OPTIONS).expect("writes");
        saves.write_text(UI_FILE, ui).expect("writes");
        let settings = Settings::load(&saves).expect("reads").expect("one");
        assert_eq!(settings.ui_scale, None, "{ui}");
        assert_eq!(settings.volume("music"), 0.4, "{ui}: the rest is read");
        let said = said_about(&mut capture, &scratch);
        let warned = said.iter().filter(|line| line.contains("not read")).count();
        assert_eq!(warned, 1, "{ui}: {said:?}");
    }
}

#[test]
fn a_version_2_file_reads_alone_and_its_save_removes_a_stale_ui_file() {
    let scratch = fanalor_testkit::scratch_root();
    let saves = Saves::in_dir(&scratch);
    saves
        .write_text(OPTIONS_FILE, "(version: 2, vsync: false)")
        .expect("writes");
    saves.write_text(UI_FILE, V1_UI).expect("writes");
    let settings = Settings::load(&saves).expect("reads").expect("one");
    assert_eq!(settings.ui_scale, None, "the stale 1.25 is not read");
    settings.save(&saves).expect("saves");
    assert_eq!(saves.read_text(UI_FILE).expect("reads"), None, "removed");
}

#[test]
fn a_removal_that_fails_is_said_and_harmless() {
    crate::logging::init(false);
    let mut capture = crate::logging::capture();
    let scratch = fanalor_testkit::scratch_root();
    let saves = Saves::in_dir(&scratch);
    // A folder where `ui.settings.ron` would be: it cannot be removed as a
    // file, whoever runs the test.
    std::fs::create_dir_all(scratch.join(UI_FILE).join("inside")).expect("blocks");
    let settings = Settings {
        ui_scale: Some(1.25),
        ..Settings::default()
    };
    settings.save(&saves).expect("the save itself succeeds");
    let said = said_about(&mut capture, &scratch);
    assert!(
        said.iter().any(|line| line.contains("could not remove")),
        "{said:?}"
    );
    assert_eq!(Settings::load(&saves).expect("reads"), Some(settings));
}
