//! The options file: version 2 round-trips; 0.5's version 1 pair reads as
//! one `Settings`, its second file removed only once a save succeeded; a
//! kept scale out of range is refused and said once.

use std::cell::RefCell;
use std::rc::Rc;

use fanalor_render::glam::Vec2;

use super::v1::UI_FILE;
use super::*;
use crate::{App, Headless};

const FRAME: f32 = 1.0 / 60.0;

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
        ui_scale: 0.75,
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
    assert_eq!(settings.ui_scale, 1.0);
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
    assert_eq!(settings.ui_scale, 1.25);
    assert_eq!(
        saves.read_text(UI_FILE).expect("reads").as_deref(),
        Some(V1_UI),
        "reading removes nothing"
    );

    settings.save(&saves).expect("saves");
    let text = saves.read_text(OPTIONS_FILE).expect("reads").expect("kept");
    assert!(text.contains("version: 2"), "{text}");
    assert!(text.contains("ui_scale: 1.25"), "{text}");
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
fn a_version_1_file_alone_loads_at_a_scale_of_one() {
    let scratch = fanalor_testkit::scratch_root();
    let saves = Saves::in_dir(&scratch);
    saves.write_text(OPTIONS_FILE, V1_OPTIONS).expect("writes");
    let settings = Settings::load(&saves).expect("reads").expect("one");
    assert_eq!(settings.version, 2);
    assert_eq!(settings.fullscreen, Fullscreen::Borderless);
    assert_eq!(settings.ui_scale, 1.0);
}

#[test]
fn a_kept_scale_of_4_5_is_refused_drawn_at_1_and_said_once() {
    crate::logging::init(false);
    let mut capture = crate::logging::capture();
    let scratch = fanalor_testkit::scratch_root();
    Saves::in_dir(&scratch)
        .write_text(OPTIONS_FILE, "(version: 2, ui_scale: 4.5)")
        .expect("writes");
    let answers = Rc::new(RefCell::new(Vec::new()));
    let seen = answers.clone();
    // A game that applies what was kept every frame, three times over.
    let app = App::default()
        .with_save_dir(&scratch)
        .with_update(move |tick| {
            let answer = Settings::apply_saved(tick).map(|s| s.ui_scale);
            seen.borrow_mut().push(answer);
        });
    let mut session = Headless::new(app).with_screen(Vec2::new(1280.0, 720.0));
    session.step(3, FRAME);

    assert_eq!(session.controls().scale(), 1.0, "drawn at 1");
    assert_eq!(*answers.borrow(), vec![Some(1.0); 3], "the scale it has");
    let said = capture
        .drain()
        .into_iter()
        .filter(|line| line.message.contains("ui scale 4.5"))
        .count();
    assert_eq!(said, 1, "said once");
}
