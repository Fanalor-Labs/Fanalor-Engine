//! `tick.measure_text` (d168), as a chat uses it: lines of any length
//! stacked from the foot of their panel, each in a rect as tall as the rows
//! it breaks into, and a tag as wide as the name in it — the chat of the
//! guide's UI page — on screens of several sizes and at several HUD sizes,
//! with no device.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use fanalor_assets::DEFAULT_FONT;
use fanalor_core::{App, Headless, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::ui::stack::Align as StackAlign;
use fanalor_scene::ui::Rect;
use fanalor_scene::{
    hierarchy, Name, SceneId, Text, TextSize, UiLayout, UiRect, UiScaling, UiStack,
};
use fanalor_testkit::{copy_bundled_font, copy_workspace_asset, scratch_root, NOTO_ARABIC};

const FRAME: f32 = 1.0 / 60.0;
const DESKTOP: Vec2 = Vec2::new(1280.0, 720.0);
const PHONE: Vec2 = Vec2::new(700.0, 390.0);
/// The chat's panel, and the points kept clear inside it and between lines.
const PANEL: Vec2 = Vec2::new(220.0, 300.0);
const PADDING: f32 = 8.0;
const SPACING: f32 = 4.0;

const SAID: [&str; 5] = [
    "hello",
    "is anybody near the old mill? I have more flour than I can carry",
    "",
    "two\nlines",
    "Donaudampfschifffahrtsgesellschaftskapitänswitwe",
];

fn spawn(world: &mut World, name: &str, rect: UiRect, parent: Option<Entity>) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Name::new(name));
    world.insert(e, rect);
    if let Some(parent) = parent {
        hierarchy::set_parent(world, e, parent).expect("parents");
    }
    e
}

/// The panel in the screen's bottom-left corner, its lines run to its foot.
fn panel(world: &mut World) -> Entity {
    let rect = UiRect::pinned(Vec2::new(0.0, 1.0), Vec2::new(16.0, -16.0), PANEL);
    let panel = spawn(world, "Chat", rect, None);
    world.insert(
        panel,
        UiStack {
            justify: StackAlign::End,
            spacing: SPACING,
            ..UiStack::default()
        },
    );
    panel
}

/// Says `words` in the chat: a new line under the last, as tall as the rows
/// it takes — the guide's.
fn say(tick: &mut Tick<'_>, panel: Entity, slot: i32, words: &str) -> Entity {
    let text = Text {
        size: 14.0,
        max_width: Some(10_000.0), // wraps at the panel's width
        rich: false,               // a player's brackets are brackets
        ..Text::new(words)
    };
    let width = PANEL.x - 2.0 * PADDING;
    let tall = tick.measure_text(&text, Some(width)).size.y;
    let rect = UiRect::pinned(Vec2::ZERO, Vec2::ZERO, Vec2::new(width, tall)).with_slot(slot);
    let line = spawn(tick.world, "Line", rect, Some(panel));
    tick.world.insert(line, text);
    line
}

/// The lines `text` is drawn on in `rect` at `scale`, and the height of
/// them, by the draw's own layout.
fn drawn(session: &Headless, line: Entity, rect: Rect, scale: f32) -> (usize, Vec2) {
    let text = session.world().get::<Text>(line).expect("a text");
    let fonts = session.fonts().expect("fonts");
    let px = fanalor_scene::text::ui_px(text, scale);
    let width = text.max_width.map(|w| w.min(rect.size().x));
    let shape = fanalor_scene::text::shape::layout_at(text, fonts, px, width).expect("a face");
    let bounds = fanalor_scene::text::shape::bounds_at(text, fonts, px, width).expect("a face");
    (shape.line_widths.len(), bounds.max - bounds.min)
}

#[test]
fn a_chat_stacks_lines_of_any_length_from_its_foot() {
    let root = scratch_root();
    copy_bundled_font(&root, DEFAULT_FONT);
    for (screen, hud_size) in [
        (DESKTOP, 1.0),
        (DESKTOP, 0.75),
        (DESKTOP, 1.15),
        (PHONE, 1.0),
        (PHONE, 1.3),
    ] {
        let at = format!("{screen} at {hud_size}");
        let lines: Rc<RefCell<Vec<Entity>>> = Rc::default();
        let (said, mut chat) = (lines.clone(), None);
        let app = App::default()
            .with_asset_root(&*root)
            .with_update(move |tick| {
                tick.ui.set_scale(hud_size);
                let panel = *chat.get_or_insert_with(|| panel(tick.world));
                let mut said = said.borrow_mut();
                if let Some(words) = SAID.get(said.len()) {
                    let slot = said.len() as i32;
                    said.push(say(tick, panel, slot, words));
                }
            });
        let mut session = Headless::new(app).with_screen(screen);
        session.step(SAID.len() as u32 + 1, FRAME);

        let scale = UiScaling::default().pixels_per_point(screen, 1.0) * hud_size;
        let points = screen / scale;
        let layout = UiLayout::from_world(session.world(), points);
        let lines = lines.borrow();
        assert_eq!(lines.len(), SAID.len());
        let mut foot = points.y - 16.0 - PADDING;
        let mut rows = 0;
        for &line in lines.iter().rev() {
            let rect = layout.rect(line).expect("laid out");
            assert!((rect.max.y - foot).abs() < 0.01, "{at}: {rect:?}, {foot}");
            let (count, size) = drawn(&session, line, rect, scale);
            assert!(
                (size.y - rect.size().y).abs() < 0.01 && size.x <= rect.size().x + 0.05,
                "{at}: drawn {size} in {rect:?}"
            );
            rows += count;
            foot = rect.min.y - SPACING;
        }
        // The question and the long word broken, "two" and "lines" apart.
        assert!(rows >= SAID.len() + 3, "{at}: the long ones broke: {rows}");
    }
}

/// A tag as wide as the name in it keeps the name on one line, where the
/// text would wrap in a rect any narrower; measured with the text still in
/// the world.
#[test]
fn a_tag_is_as_wide_as_its_name() {
    let root = scratch_root();
    copy_bundled_font(&root, DEFAULT_FONT);
    let measured: Rc<Cell<TextSize>> = Rc::default();
    let seen = measured.clone();
    let mut app = App::default().with_asset_root(&*root);
    let tag = spawn(
        &mut app.world,
        "Tag",
        UiRect::pinned(Vec2::ONE, Vec2::splat(-16.37), Vec2::new(10.0, 10.0)),
        None,
    );
    app.world.insert(
        tag,
        Text {
            size: 17.0,
            max_width: Some(10_000.0),
            ..Text::new("Rafa of the Old Mill")
        },
    );
    let app = app.with_fixed_update(|_| {}).with_update(move |tick| {
        for (_, text) in tick.world.query::<Text>() {
            seen.set(tick.measure_text(text, None));
        }
        if let Some(rect) = tick.world.get_mut::<UiRect>(tag) {
            *rect = UiRect::pinned(Vec2::ONE, Vec2::splat(-16.37), seen.get().size);
        }
    });
    let mut session = Headless::new(app).with_screen(DESKTOP);
    session.step(1, FRAME);
    let measured = measured.get();
    assert_eq!(measured.lines, 1);
    assert!(measured.size.x > 100.0 && measured.size.x < 200.0);
    let rect = UiLayout::from_world(session.world(), DESKTOP)
        .rect(tag)
        .expect("laid out");
    assert_eq!(drawn(&session, tag, rect, 1.0).0, 1);
    let narrower = Rect::new(rect.min, rect.max - Vec2::new(0.5, 0.0));
    assert_eq!(drawn(&session, tag, narrower, 1.0).0, 2);
}

/// Every hook measures; a keyed text is the string of the language the
/// frame has switched to so far; and what a game measures with is back in
/// place after the turn.
#[test]
fn a_keyed_text_is_measured_in_the_language_just_chosen() {
    let root = scratch_root();
    copy_bundled_font(&root, DEFAULT_FONT);
    let dir = root.join("locale");
    std::fs::create_dir_all(&dir).expect("a folder");
    for (language, string) in [("en", "Leave"), ("es", "Abandonar la partida")] {
        let table = format!(r#"(version: 2, strings: {{"menu.leave": "{string}"}})"#);
        std::fs::write(dir.join(format!("{language}.ron")), table).expect("writes");
    }
    let sizes: Rc<RefCell<Vec<(&str, TextSize)>>> = Rc::default();
    let keyed = Text {
        key: Some("menu.leave".to_owned()),
        size: 20.0,
        ..Text::new("")
    };
    let hook = |name: &'static str| {
        let (sizes, keyed) = (sizes.clone(), keyed.clone());
        move |tick: &mut Tick<'_>| {
            if name == "frame" {
                let plain = Text {
                    key: None,
                    ..keyed.clone()
                };
                for string in ["Leave", "Abandonar la partida"] {
                    let said = Text {
                        content: string.to_owned(),
                        ..plain.clone()
                    };
                    sizes
                        .borrow_mut()
                        .push((string, tick.measure_text(&said, None)));
                }
                let size = tick.measure_text(&keyed, None);
                sizes.borrow_mut().push(("en", size));
                assert!(tick.locale.set_language("es"));
            }
            let size = tick.measure_text(&keyed, None);
            sizes.borrow_mut().push((name, size));
        }
    };
    let app = App::default()
        .with_asset_root(&*root)
        .with_update(hook("frame"))
        .with_fixed_update(hook("fixed"))
        .with_late_update(hook("late"));
    let mut session = Headless::new(app);
    session.step(1, FRAME);
    let sizes = sizes.borrow();
    let of = |name: &str| {
        let found = sizes.iter().find(|(n, _)| *n == name);
        found.unwrap_or_else(|| panic!("{name} measured")).1
    };
    let (english, spanish) = (of("Leave"), of("Abandonar la partida"));
    assert!(spanish.size.x > 2.0 * english.size.x);
    assert_eq!(of("en"), english);
    for hook in ["frame", "fixed", "late"] {
        assert_eq!(of(hook), spanish, "{hook}");
    }
    assert!(session.fonts().is_some(), "the turn gave them back");
}

/// Whichever hook switches the language and measures a text in it, the
/// frame draws that text as it was measured: the new string in the new
/// language's fonts, no glyph missing — to a language with a font of its
/// own, and from one.
#[test]
fn a_language_switched_in_any_hook_is_drawn_whole_that_frame() {
    let root = scratch_root();
    copy_bundled_font(&root, DEFAULT_FONT);
    copy_workspace_asset(&root, NOTO_ARABIC);
    let dir = root.join("locale");
    std::fs::create_dir_all(&dir).expect("a folder");
    let strings = [("en", "Welcome", ""), ("ar", "مرحبا", NOTO_ARABIC)];
    for (language, string, font) in strings {
        let fonts = if font.is_empty() {
            String::new()
        } else {
            format!("{font:?}")
        };
        let table = format!(r#"(version: 2, fonts: [{fonts}], strings: {{"hello": "{string}"}})"#);
        std::fs::write(dir.join(format!("{language}.ron")), table).expect("writes");
    }
    for hook in ["frame", "fixed", "late"] {
        for ((from, ..), (to, string, _)) in [(strings[0], strings[1]), (strings[1], strings[0])] {
            let at = format!("{from} to {to} in the {hook} hook");
            let mut app = App::default().with_asset_root(&*root).with_language(from);
            let label = spawn(&mut app.world, "Label", UiRect::default(), None);
            app.world.insert(
                label,
                Text {
                    key: Some("hello".to_owned()),
                    size: 20.0,
                    ..Text::new("")
                },
            );
            let measured: Rc<Cell<Option<TextSize>>> = Rc::default();
            let seen = measured.clone();
            let switch = move |tick: &mut Tick<'_>| {
                if seen.get().is_none() {
                    assert!(tick.locale.set_language(to));
                    let text = tick.world.get::<Text>(label).expect("the label");
                    seen.set(Some(tick.measure_text(text, None)));
                }
            };
            let app = match hook {
                "frame" => app.with_update(switch),
                "fixed" => app.with_fixed_update(switch),
                _ => app.with_late_update(switch),
            };
            let mut session = Headless::new(app).with_screen(DESKTOP);
            while measured.get().is_none() {
                assert!(session.frames() < 10, "{at}: never ran");
                session.step(1, FRAME);
            }
            let text = session.world().get::<Text>(label).expect("the label");
            assert_eq!(text.content, string, "{at}");
            let fonts = session.fonts().expect("fonts");
            let drawn = fanalor_scene::text::shape::layout_at(text, fonts, 20, None);
            let drawn = drawn.expect("a face");
            assert!(drawn.glyphs.iter().all(|g| g.key.glyph != 0), "{at}: boxes");
            let measured = measured.get().expect("measured").size;
            assert!(
                (measured.x - drawn.width()).abs() < 0.01,
                "{at}: {measured}"
            );
        }
    }
}

/// A game that keeps `&'a Tick<'a>` builds: what the tick measures with
/// did not make its lifetime invariant. That this compiles is the test.
#[test]
fn a_tick_may_be_lent_for_less_than_it_lives() {
    fn shorter<'short, 'long: 'short>(tick: &'short Tick<'long>) -> &'short Tick<'short> {
        tick
    }
    let _ = shorter;
}
