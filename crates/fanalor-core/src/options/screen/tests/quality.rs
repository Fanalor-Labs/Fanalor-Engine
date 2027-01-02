//! The graphics quality row: shown in a 3D game, worked by a mouse, a
//! finger, the keys and a pad, kept by Back and put back by the next run;
//! and the whole screen within a phone's on its side.

use fanalor_ecs::World;
use fanalor_scene::{Camera3D, UiDropdown, UiHidden, UiLayout};

use super::language::{entity_edited, game_with};
use super::*;
use crate::input::{PadButton, TouchPhase};
use crate::{GraphicsQuality, MouseButton};

const ROW: &str = "Graphics quality";
/// The shipped prefab's row.
const QUALITY_ROW: &str = "000000000022";
/// A phone on its side: every one of them is this tall in points.
const PHONE: Vec2 = Vec2::new(960.0, 540.0);

/// A game with a 3D camera, its options open on a screen of `size`.
fn game_3d(saves: &Path, size: Vec2) -> Harness {
    let mut app = App::default();
    let camera = app.world.spawn();
    app.world.insert(camera, Camera3D::default());
    let mut h = harness_with(app, saves);
    h.session = h.session.with_screen(size);
    h.session.step(1, FRAME);
    h
}

fn quality(h: &Harness) -> GraphicsQuality {
    h.session.graphics().quality()
}

fn hidden(world: &World) -> bool {
    world.get::<UiHidden>(named(world, ROW)).is_some()
}

/// The middle of the row, on a screen of `size`.
fn row_center(h: &Harness, size: Vec2) -> Vec2 {
    let world = h.session.world();
    let rect = UiLayout::from_world(world, size).rect(named(world, ROW));
    rect.expect("laid out").center()
}

#[test]
fn a_3d_game_has_the_row_and_each_step_is_drawn_and_kept() {
    let dir = fanalor_testkit::scratch_root();
    let mut h = game_3d(&dir, Vec2::new(1280.0, 720.0));
    let world = h.session.world();
    assert!(!hidden(world));
    assert_eq!(
        world
            .get::<UiDropdown>(named(world, ROW))
            .map(|d| d.options.clone()),
        Some(vec![
            "Graphics: low".to_owned(),
            "Graphics: medium".to_owned(),
            "Graphics: high".to_owned()
        ])
    );
    assert_eq!(shown(world, ROW), "Graphics: high", "a computer's");

    for (steps, want, words) in [
        (-1, GraphicsQuality::Medium, "Graphics: medium"),
        (-1, GraphicsQuality::Low, "Graphics: low"),
        (2, GraphicsQuality::High, "Graphics: high"),
        (-2, GraphicsQuality::Low, "Graphics: low"),
    ] {
        choose(&mut h, ROW, steps);
        assert_eq!(quality(&h), want);
        assert_eq!(shown(h.session.world(), ROW), words);
    }
    press(&mut h, "Back");
    let kept = Settings::load(&crate::Saves::in_dir(&dir));
    assert_eq!(
        kept.expect("reads").expect("kept").quality,
        Some(GraphicsQuality::Low)
    );

    // The next run.
    let mut started = false;
    let app = App::default()
        .with_save_dir(&*dir)
        .with_update(move |tick| {
            if !std::mem::replace(&mut started, true) {
                Settings::apply_saved(tick).expect("kept");
            }
        });
    let mut next = Headless::new(app);
    assert_eq!(next.graphics().quality(), GraphicsQuality::High);
    next.step(1, FRAME);
    assert_eq!(next.graphics().quality(), GraphicsQuality::Low);
}

#[test]
fn back_without_a_choice_keeps_no_quality() {
    let dir = fanalor_testkit::scratch_root();
    let mut h = game_3d(&dir, Vec2::new(1280.0, 720.0));
    press(&mut h, "VSync");
    press(&mut h, "Back");
    let kept = Settings::load(&crate::Saves::in_dir(&dir));
    assert_eq!(kept.expect("reads").expect("kept").quality, None);
}

#[test]
fn back_with_a_later_versions_level_in_the_file_keeps_the_rest() {
    let dir = fanalor_testkit::scratch_root();
    let saves = crate::Saves::in_dir(&dir);
    let later = "(version: 2, windowed_size: Some((1600, 900)), quality: Some(Ultra), \
                 ui_scale: Some(0.75), language: Some(\"es\"))";
    saves
        .write_text(crate::options::OPTIONS_FILE, later)
        .expect("writes");
    let mut h = game_3d(&dir, Vec2::new(1280.0, 720.0));
    press(&mut h, "VSync");
    press(&mut h, "Back");
    let kept = Settings::load(&saves).expect("reads").expect("kept");
    assert_eq!(kept.windowed_size, Some((1600, 900)));
    assert_eq!(kept.ui_scale, Some(0.75));
    assert_eq!(kept.language.as_deref(), Some("es"));
    assert_eq!(kept.quality, None);
}

#[test]
fn a_mouse_a_finger_and_a_pad_pick_a_level() {
    let size = PHONE;
    // A list opens under its row, or over it, a line a choice: where the
    // first of them is, asked of the screen itself.
    let pick = |h: &mut Harness, index: usize, press: &dyn Fn(&mut Headless, Vec2)| {
        let row = row_center(h, size);
        press(&mut h.session, row);
        let list = h.session.ui().open_list().expect("the list is open");
        assert_eq!(list, named(h.session.world(), ROW));
        let world = h.session.world();
        let row = UiLayout::from_world(world, size)
            .rect(list)
            .expect("laid out");
        let screen = fanalor_scene::ui::Rect::new(Vec2::ZERO, size);
        let lines = world
            .get::<UiDropdown>(list)
            .and_then(|d| d.list(row, screen));
        let line = lines.expect("its lines").row(index).center();
        press(&mut h.session, line);
        assert!(h.session.ui().open_list().is_none(), "picked");
    };
    let click = |session: &mut Headless, at: Vec2| {
        session.input_mut().on_cursor_moved(at);
        session.input_mut().on_mouse_button(MouseButton::Left, true);
        session.step(1, FRAME);
        session
            .input_mut()
            .on_mouse_button(MouseButton::Left, false);
        session.step(1, FRAME);
    };
    let touch = |session: &mut Headless, at: Vec2| {
        session.input_mut().on_touch(7, TouchPhase::Started, at);
        session.step(1, FRAME);
        session.input_mut().on_touch(7, TouchPhase::Ended, at);
        session.step(1, FRAME);
    };
    let dir = fanalor_testkit::scratch_root();
    let mut h = game_3d(&dir, size);
    pick(&mut h, 0, &click);
    assert_eq!(quality(&h), GraphicsQuality::Low);
    pick(&mut h, 1, &touch);
    assert_eq!(quality(&h), GraphicsQuality::Medium);

    // The pad: down the page from VSync, South, up one, South.
    let button = |h: &mut Harness, button: PadButton| {
        h.session.input_mut().on_pad_button(0, button, true);
        h.session.step(1, FRAME);
        h.session.input_mut().on_pad_button(0, button, false);
        h.session.step(1, FRAME);
    };
    let vsync = named(h.session.world(), "VSync");
    h.session.focus(Some(vsync));
    button(&mut h, PadButton::DPadDown);
    assert_eq!(
        h.session.ui().focused(),
        Some(named(h.session.world(), ROW)),
        "the row after VSync"
    );
    button(&mut h, PadButton::South);
    button(&mut h, PadButton::DPadUp);
    button(&mut h, PadButton::South);
    assert_eq!(quality(&h), GraphicsQuality::Low);
}

#[test]
fn a_2d_game_has_no_row_unless_it_asks_and_a_3d_one_may_refuse_it() {
    let dir = fanalor_testkit::scratch_root();
    assert!(hidden(harness(&dir).session.world()), "no 3D camera");
    for (asked, three_d) in [(true, false), (false, true)] {
        let mut opened = false;
        let mut app = App::default()
            .with_save_dir(&*dir)
            .with_update(move |tick| {
                if !std::mem::replace(&mut opened, true) {
                    let config = OptionsConfig {
                        quality: Some(asked),
                        ..OptionsConfig::default()
                    };
                    OptionsScreen::open(tick, &config).expect("opens");
                }
            });
        if three_d {
            let camera = app.world.spawn();
            app.world.insert(camera, Camera3D::default());
        }
        let mut session = Headless::new(app);
        session.step(2, FRAME);
        assert_eq!(hidden(session.world()), !asked);
    }
}

#[test]
fn a_copy_of_the_prefab_from_before_the_row_opens_without_it() {
    crate::logging::init(false);
    let mut capture = crate::logging::capture();
    let root = game_with(&[], |prefab| {
        entity_edited(&prefab, QUALITY_ROW, |_| String::new())
    });
    let saves = fanalor_testkit::scratch_root();
    let h = harness_with(App::default().with_asset_root(&*root), &saves);
    assert!(h.screen.borrow().is_some(), "opened");
    let warned = capture
        .drain()
        .into_iter()
        .filter(|l| l.level == log::Level::Warn && l.message.contains(ROW))
        .count();
    assert_eq!(warned, 0);
}

#[test]
fn a_phone_on_its_side_has_the_whole_screen() {
    let dir = fanalor_testkit::scratch_root();
    let english = r#"(version: 2, strings: {"language.name": "English"})"#;
    let root = game_with(&[("en", english), ("es", english)], |prefab| prefab);
    let mut app = App::default().with_asset_root(&*root).with_language("en");
    let camera = app.world.spawn();
    app.world.insert(camera, Camera3D::default());
    // Every row there is: a 3D game in two languages.
    let mut h = harness_with(app, &dir);
    h.session = h.session.with_screen(PHONE);
    h.session.step(1, FRAME);
    let screen = fanalor_scene::ui::Rect::new(Vec2::ZERO, PHONE);
    let rect = |h: &Harness, part: &str| {
        let world = h.session.world();
        UiLayout::from_world(world, PHONE)
            .rect(named(world, part))
            .unwrap_or_else(|| panic!("{part} is laid out"))
    };
    let within = |outer: fanalor_scene::ui::Rect, inner: fanalor_scene::ui::Rect| {
        outer.contains(inner.min) && outer.contains(inner.max - Vec2::splat(0.01))
    };
    for part in ["Options", "Display tab", "Controls tab", "Back"] {
        assert!(within(screen, rect(&h, part)), "{part}");
    }
    let page = rect(&h, "Display");
    let mut above = page.min.y;
    for part in [
        "Display mode",
        "Resolution",
        "VSync",
        ROW,
        "HUD size",
        "Language",
    ] {
        let row = rect(&h, part);
        assert!(within(page, row), "{part}: {row:?} of {page:?}");
        assert!(row.min.y >= above, "{part} under the one before");
        above = row.max.y;
    }
    for (tab, page, list) in [
        ("Controls tab", "Controls", "Bindings"),
        ("Audio tab", "Audio", "Volumes"),
    ] {
        press(&mut h, tab);
        let (page, list) = (rect(&h, page), rect(&h, list));
        assert!(within(page, list), "{list:?} of {page:?}");
    }
}

#[test]
fn twenty_buses_scroll_inside_their_page_and_the_focus_shows_the_last() {
    let dir = fanalor_testkit::scratch_root();
    let root = game_with(&[], |prefab| prefab);
    let buses = (0..20)
        .map(|n| format!("(name: \"bus_{n}\")"))
        .collect::<Vec<_>>();
    let buses = format!("(version: 1, buses: [{}])", buses.join(", "));
    std::fs::write(root.join("default.buses.ron"), buses).expect("the buses");
    let mut h = harness_with(App::default().with_asset_root(&*root), &dir);
    h.session = h.session.with_screen(PHONE);
    press(&mut h, "Audio tab");
    let last = named(h.session.world(), "Volume: bus_19");
    let at = |h: &Harness| {
        let layout = UiLayout::from_world(h.session.world(), PHONE);
        let rect = |name| {
            layout
                .rect(named(h.session.world(), name))
                .expect("laid out")
        };
        // The list clips what is past it, so it never reaches Back.
        assert!(rect("Volumes").max.y <= rect("Back").min.y);
        (rect("Volumes"), layout.rect(last).expect("laid out"))
    };
    let (list, row) = at(&h);
    assert!(row.min.y > list.max.y, "past the list: {row:?} of {list:?}");
    for _ in 0..60 {
        if h.session.ui().focused() == Some(last) {
            break;
        }
        tap(&mut h.session, KeyCode::ArrowDown);
    }
    assert_eq!(h.session.ui().focused(), Some(last), "reached by the keys");
    h.session.step(1, FRAME);
    let (list, row) = at(&h);
    assert!(
        list.min.y <= row.min.y && row.max.y <= list.max.y + 0.01,
        "shown: {row:?} of {list:?}"
    );
}
