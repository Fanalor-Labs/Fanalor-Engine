//! What a start applies: a kept HUD size, or none — the game's own scale
//! then stands — and a `ui.settings.ron` kept alone, as 0.5 applied it.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use fanalor_render::glam::Vec2;

use super::*;
use crate::{App, Headless};

const FRAME: f32 = 1.0 / 60.0;

/// What a start answered and the UI's scale after it.
struct Started {
    answers: Vec<Option<Option<f32>>>,
    scale: f32,
}

/// `frames` frames of a game that sets its own scale of `game` (if any)
/// and then applies what `dir` keeps, every frame.
fn start(dir: &Path, game: Option<f32>, frames: u32) -> Started {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let seen = answers.clone();
    let app = App::default().with_save_dir(dir).with_update(move |tick| {
        if let Some(scale) = game {
            tick.ui.set_scale(scale);
        }
        let answer = Settings::apply_saved(tick).map(|s| s.ui_scale);
        seen.borrow_mut().push(answer);
    });
    let mut session = Headless::new(app).with_screen(Vec2::new(1280.0, 720.0));
    session.step(frames, FRAME);
    let scale = session.controls().scale();
    let answers = answers.borrow().clone();
    Started { answers, scale }
}

#[test]
fn a_kept_scale_of_4_5_is_refused_drawn_at_1_and_said_once() {
    crate::logging::init(false);
    let mut capture = crate::logging::capture();
    let scratch = fanalor_testkit::scratch_root();
    Saves::in_dir(&scratch)
        .write_text(OPTIONS_FILE, "(version: 2, ui_scale: Some(4.5))")
        .expect("writes");
    // A game that applies what was kept every frame, three times over.
    let started = start(&scratch, None, 3);
    assert_eq!(started.scale, 1.0, "drawn at 1");
    assert_eq!(
        started.answers,
        vec![Some(Some(1.0)); 3],
        "the scale it has"
    );
    let said = capture
        .drain()
        .into_iter()
        .filter(|line| line.message.contains("ui scale 4.5"))
        .count();
    assert_eq!(said, 1, "said once");
}

#[test]
fn with_no_hud_size_kept_the_games_1_25_stands() {
    let scratch = fanalor_testkit::scratch_root();
    let saves = Saves::in_dir(&scratch);
    saves
        .write_text(OPTIONS_FILE, "(version: 2, volumes: {\"music\": 0.4})")
        .expect("writes");
    let started = start(&scratch, Some(1.25), 1);
    assert_eq!(started.scale, 1.25);
    assert_eq!(started.answers, vec![Some(None)], "the display applied");

    // `apply` with no scale leaves the scale, as `..Settings::default()`
    // builds it.
    let applied = Rc::new(RefCell::new(None));
    let seen = applied.clone();
    let app = App::default().with_update(move |tick| {
        tick.ui.set_scale(1.25);
        Settings::default().apply(tick);
        *seen.borrow_mut() = Some(tick.ui.scale());
    });
    let mut session = Headless::new(app).with_screen(Vec2::new(1280.0, 720.0));
    session.step(1, FRAME);
    assert_eq!(*applied.borrow(), Some(1.25));
}

#[test]
fn a_0_5_options_file_alone_keeps_the_games_1_25() {
    let scratch = fanalor_testkit::scratch_root();
    Saves::in_dir(&scratch)
        .write_text(OPTIONS_FILE, "(version: 1, vsync: false)")
        .expect("writes");
    let started = start(&scratch, Some(1.25), 1);
    assert_eq!(started.scale, 1.25, "not dropped to 1 on the upgrade");
    assert_eq!(started.answers, vec![Some(None)]);
}

#[test]
fn a_ui_file_kept_alone_is_applied_as_0_5_did() {
    // No options file, then one that will not read: either way the
    // `ui.settings.ron` alone is the player's HUD size.
    for options in [None, Some("(version: 1, fullscreen: Sideways)")] {
        let scratch = fanalor_testkit::scratch_root();
        let saves = Saves::in_dir(&scratch);
        if let Some(text) = options {
            saves.write_text(OPTIONS_FILE, text).expect("writes");
        }
        saves
            .write_text("ui.settings.ron", "(version: 1, scale: 1.25)")
            .expect("writes");
        let started = start(&scratch, None, 2);
        assert_eq!(started.scale, 1.25, "{options:?}");
        assert_eq!(
            started.answers,
            vec![None, None],
            "{options:?}: no display applied"
        );
        assert_eq!(Settings::kept_ui_scale(&saves), Some(1.25));
    }
}

#[test]
fn a_kept_language_is_applied_unless_its_table_is_gone() {
    let root = fanalor_testkit::scratch_root();
    let locale = root.join(fanalor_scene::locale::LOCALE_DIR);
    std::fs::create_dir_all(&locale).expect("the locale folder");
    std::fs::write(locale.join("es.ron"), "(version: 2)").expect("a table");
    let language_after = |kept: &str| {
        let saves = fanalor_testkit::scratch_root();
        Saves::in_dir(&saves)
            .write_text(
                OPTIONS_FILE,
                &format!("(version: 2, language: Some({kept:?}))"),
            )
            .expect("writes");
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
        session.locale().language().to_owned()
    };
    assert_eq!(language_after("es"), "es");
    assert_eq!(language_after("fr"), "en", "no table: the game's stays");
}
