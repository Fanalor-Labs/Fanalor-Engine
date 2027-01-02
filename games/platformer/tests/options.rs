//! The options screen from the pause menu, played headless: Escape, Options,
//! the Controls tab, jump rebound to J, Back — and in the next session, with the same player
//! folder, J jumps and Space does not. The HUD size the same way, through
//! the one options file, and 0.5's pair of files read as one.

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_core::options::OPTIONS_FILE;
use fanalor_core::{App, Headless, KeyCode, Saves};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::{Name, Text, Transform2D};
use platformer::components::Walker;
use platformer::{Platformer, FIRST_LEVEL};

#[path = "../../courtyard/tests/support/reload.rs"]
mod reload;

const FRAME: f32 = 1.0 / 60.0;

/// The first level with a screen the controls take input on, keeping the
/// player's files in `dir`.
fn session(dir: &Path) -> Headless {
    session_of(dir, Platformer::default())
}

fn session_of(dir: &Path, game: impl fanalor_core::Game + 'static) -> Headless {
    let mut app = App::default().with_save_dir(dir).with_game(game);
    app.gravity = Vec2::new(0.0, -9.81);
    let session = Headless::open(app, &AssetPath::new(FIRST_LEVEL).expect("a path"))
        .expect("the level loads")
        .with_screen(Vec2::new(1280.0, 720.0));
    let mut session = session;
    // Landed.
    session.step(60, FRAME);
    session
}

fn find(world: &World, name: &str) -> Option<Entity> {
    world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == name)
        .map(|(e, _)| e)
}

fn named(world: &World, name: &str) -> Entity {
    find(world, name).unwrap_or_else(|| panic!("nothing named {name:?}"))
}

fn tap(session: &mut Headless, key: KeyCode) {
    session.input_mut().on_key(key, true, false);
    session.step(1, FRAME);
    session.input_mut().on_key(key, false, false);
    session.step(1, FRAME);
}

/// Focuses the control called `name` and presses Enter on it.
fn press(session: &mut Headless, name: &str) {
    let control = named(session.world(), name);
    session.focus(Some(control));
    tap(session, KeyCode::Enter);
}

fn height(session: &Headless) -> f32 {
    let (walker, _) = session
        .world()
        .query::<Walker>()
        .next()
        .expect("the level has a walker");
    session
        .world()
        .get::<Transform2D>(walker)
        .expect("a transform")
        .translation
        .y
}

/// How far the walker rises while `key` is held for a third of a second.
fn rise(session: &mut Headless, key: KeyCode) -> f32 {
    let start = height(session);
    let mut highest = start;
    session.input_mut().on_key(key, true, false);
    for _ in 0..20 {
        session.step(1, FRAME);
        highest = highest.max(height(session));
    }
    session.input_mut().on_key(key, false, false);
    session.step(60, FRAME);
    highest - start
}

#[test]
fn jump_rebound_in_the_options_is_jump_in_the_next_session() {
    let scratch = fanalor_testkit_free_scratch();
    let dir = scratch.0.clone();
    {
        let mut first = session(&dir);
        tap(&mut first, KeyCode::Escape);
        assert!(find(first.world(), "Pause").is_some(), "Escape pauses");

        press(&mut first, "Options button");
        assert!(find(first.world(), "Pause").is_none());
        assert!(
            find(first.world(), "Options").is_some(),
            "the options screen is open"
        );

        // The controls are on their own tab.
        press(&mut first, "Controls tab");
        press(&mut first, "Binding: jump");
        tap(&mut first, KeyCode::KeyJ);
        let row = named(first.world(), "Binding: jump");
        let shown = fanalor_scene::hierarchy::descendants(first.world(), row)
            .into_iter()
            .find_map(|e| first.world().get::<Text>(e).map(|t| t.content.clone()));
        assert_eq!(shown.as_deref(), Some("Jump: J / Pad South"));

        press(&mut first, "Back");
        assert!(find(first.world(), "Options").is_none());
        assert!(
            find(first.world(), "Pause").is_some(),
            "back to the pause menu"
        );
        tap(&mut first, KeyCode::Escape);
        assert!(
            find(first.world(), "Pause").is_none(),
            "and back to the game"
        );
    }

    // A new session: the game's own map, with the player's controls over it.
    let mut second = session(&dir);
    let by_space = rise(&mut second, KeyCode::Space);
    let by_j = rise(&mut second, KeyCode::KeyJ);
    assert!(by_space < 0.05, "Space no longer jumps: rose {by_space}");
    assert!(by_j > 0.5, "J jumps: rose {by_j}");
}

#[test]
fn the_level_stands_still_under_the_pause_menu() {
    let scratch = fanalor_testkit_free_scratch();
    let mut paused = session(&scratch.0);
    tap(&mut paused, KeyCode::Escape);
    let start = height(&paused);
    assert!(
        rise(&mut paused, KeyCode::Space) < 0.05,
        "no jump while paused"
    );
    assert!((height(&paused) - start).abs() < 0.05);
}

/// The editor puts new code in within a play: the world stays, with the menu
/// the old game opened, and the new game knows nothing of it.
#[test]
fn a_reload_under_either_menu_leaves_none_behind() {
    let scratch = fanalor_testkit_free_scratch();
    let asked = std::rc::Rc::new(std::cell::Cell::new(false));
    let game = reload::Reloads {
        game: Platformer::default(),
        asked: asked.clone(),
    };
    let mut session = session_of(&scratch.0, game);
    for options in [false, true] {
        tap(&mut session, KeyCode::Escape);
        if options {
            press(&mut session, "Options button");
            assert!(find(session.world(), "Options").is_some());
        }
        asked.set(true);
        session.step(1, FRAME);
        for menu in ["Pause", "Options"] {
            assert!(find(session.world(), menu).is_none(), "{menu}");
        }
        tap(&mut session, KeyCode::Escape);
        press(&mut session, "Resume button");
        assert!(find(session.world(), "Pause").is_none(), "its own resumes");
    }
}

#[test]
fn the_hud_size_chosen_in_the_options_is_the_next_sessions() {
    let scratch = fanalor_testkit_free_scratch();
    let dir = scratch.0.clone();
    {
        let mut first = session(&dir);
        assert_eq!(first.controls().scale(), 1.0, "nothing kept yet");
        tap(&mut first, KeyCode::Escape);
        press(&mut first, "Options button");
        // Three steps of 0.05 along the HUD size row, on the Display tab.
        let row = named(first.world(), "HUD size");
        first.focus(Some(row));
        for _ in 0..3 {
            tap(&mut first, KeyCode::ArrowRight);
        }
        assert_eq!(first.controls().scale(), 1.15);
        press(&mut first, "Back");
        tap(&mut first, KeyCode::Escape);
    }
    let saves = Saves::in_dir(&dir);
    let text = saves.read_text(OPTIONS_FILE).expect("reads").expect("kept");
    assert!(text.contains("version: 2"), "{text}");
    assert!(text.contains("ui_scale: Some(1.15)"), "{text}");

    // A new session: `Platformer::start` applies what was kept.
    let second = session(&dir);
    assert_eq!(second.controls().scale(), 1.15);
}

#[test]
fn a_0_5_pair_is_read_as_one_and_kept_as_one_file() {
    let scratch = fanalor_testkit_free_scratch();
    let dir = scratch.0.clone();
    let saves = Saves::in_dir(&dir);
    saves
        .write_text(OPTIONS_FILE, "(version: 1, volumes: {\"music\": 0.4})")
        .expect("writes");
    saves
        .write_text("ui.settings.ron", "(version: 1, scale: 1.15)")
        .expect("writes");
    {
        let mut first = session(&dir);
        assert_eq!(first.controls().scale(), 1.15, "the pair, read as one");
        tap(&mut first, KeyCode::Escape);
        press(&mut first, "Options button");
        press(&mut first, "Back");
        tap(&mut first, KeyCode::Escape);
    }
    let text = saves.read_text(OPTIONS_FILE).expect("reads").expect("kept");
    assert!(text.contains("version: 2"), "{text}");
    assert!(text.contains("ui_scale: Some(1.15)"), "{text}");
    assert_eq!(saves.read_text("ui.settings.ron").expect("reads"), None);

    let second = session(&dir);
    assert_eq!(second.controls().scale(), 1.15, "from version 2 alone");
}

/// A folder removed when dropped (kept for a failed test when
/// `FANALOR_KEEP_SCRATCH` is set), as `fanalor_testkit::Scratch` is.
struct Folder(std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        if !(std::thread::panicking() && std::env::var_os("FANALOR_KEEP_SCRATCH").is_some()) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

/// A fresh folder for the player's files. The crate has no dev-dependencies
/// (see its manifest), so not `fanalor_testkit::scratch_root`.
fn fanalor_testkit_free_scratch() -> Folder {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "platformer-options-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    Folder(dir)
}
