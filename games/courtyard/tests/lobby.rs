//! The lobby screen (`-- --lobby`, `?lobby`) laid out on a phone held
//! either way and on a desktop window, headless: every control a finger
//! presses at least 48 CSS pixels (Material's 48 dp, past Apple's 44 pt)
//! both ways, inside the screen, none over another, its words inside it
//! — the rows' with the longest the engine writes — and no text under 12
//! CSS pixels; a finger on a control takes it; the arrows reach every
//! control, in a browser too, where Host and Find are off.
//!
//! The phones are 844 × 390 and 390 × 844 CSS pixels at three device
//! pixels each. The UI's points do not depend on the device pixels (the
//! project's `UiScaling` works from the shorter side either way), so the
//! headless screen is the CSS pixels at one pixel each: the same layout,
//! and a finger placed in CSS pixels.

use std::path::Path;

use courtyard::{Courtyard, Pilot, Session, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::input::TouchPhase;
use fanalor_core::{App, Headless, WindowConfig};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::ui::Rect;
use fanalor_scene::{hierarchy, Name, Text, UiButton, UiHidden, UiLayout, UiRect, UiScaling};

/// A screen the lobby is tried on: its size in CSS pixels and how many
/// device pixels each is.
struct Screen {
    what: &'static str,
    css: Vec2,
    device_pixels: f32,
}

const LANDSCAPE: Screen = Screen {
    what: "a phone held sideways",
    css: Vec2::new(844.0, 390.0),
    device_pixels: 3.0,
};
const PORTRAIT: Screen = Screen {
    what: "a phone held upright",
    css: Vec2::new(390.0, 844.0),
    device_pixels: 3.0,
};
const DESKTOP: Screen = Screen {
    what: "a desktop window",
    css: Vec2::new(1200.0, 600.0),
    device_pixels: 1.0,
};

/// The least a control a finger presses may be, in CSS pixels, either
/// way: Material's 48 dp (a dp is a CSS pixel), past Apple's 44 pt.
const FINGER: f32 = 48.0;
/// The least a text may be tall, in CSS pixels.
const READABLE: f32 = 12.0;

/// What a finger presses on the menu and in the room.
const MENU: [&str; 5] = ["Name", "Host", "Find on LAN", "Address", "Join"];
const ROOM: [&str; 3] = ["Ready", "Start", "Leave"];

/// The longest words a row is given: a name typed to the name field's
/// 16 characters (a server is "<name>'s game"), and the most the engine's
/// lobby screen says of a server or a player (`labels.rs`).
const LONGEST_NAME: &str = "WWWWWWWWWWWWWWWW";
const LONGEST_SERVER_NAME: &str = "WWWWWWWWWWWWWWWW's game";
const LONGEST_SERVER: &str = "16/16 · playing · another version";
const LONGEST_PLAYER: &str = "you · host · not ready";

/// The game as it ships, opening on its lobby screen.
fn app() -> App {
    App::new(WindowConfig::default())
        .with_asset_root(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
        .with_game(Courtyard::new(Session::Menu, Pilot::Keys))
}

/// How the courtyard's UI shrinks on a small screen, as the app loads it
/// from the project's render settings.
fn scaling() -> UiScaling {
    Headless::new(app()).into_app().ui_scaling()
}

/// A screen laid out by the project's scaling.
struct Laid<'a> {
    screen: &'a Screen,
    /// CSS pixels per UI point.
    k: f32,
    /// The screen in UI points.
    points: Vec2,
}

impl<'a> Laid<'a> {
    fn new(screen: &'a Screen, scaling: &UiScaling) -> Self {
        let pixels = screen.css * screen.device_pixels;
        let k = scaling.pixels_per_point(pixels, screen.device_pixels) / screen.device_pixels;
        Self {
            screen,
            k,
            points: screen.css / k,
        }
    }

    fn what(&self) -> &'static str {
        self.screen.what
    }

    /// `entity`'s box, in CSS pixels.
    fn rect(&self, world: &World, entity: Entity) -> Rect {
        let rect = UiLayout::from_world(world, self.points)
            .rect(entity)
            .unwrap_or_else(|| panic!("{}: {entity:?} is not laid out", self.what()));
        Rect::new(rect.min * self.k, rect.max * self.k)
    }

    /// Where a finger takes `control`: its box and every box under it,
    /// which picks as the control (a field's own background).
    fn pressable(&self, world: &World, control: Entity) -> Rect {
        hierarchy::descendants(world, control)
            .into_iter()
            .filter(|&e| world.get::<UiRect>(e).is_some())
            .fold(self.rect(world, control), |all, e| {
                all.union(self.rect(world, e))
            })
    }
}

/// The courtyard opened on its lobby screen, on `screen`.
fn lobby(screen: &Screen) -> Headless {
    let scene = AssetPath::new(FIRST_SCENE).expect("a valid path");
    let mut session = Headless::open(app(), &scene)
        .expect("the courtyard loads")
        .with_screen(screen.css);
    session.step(2, 1.0 / 60.0);
    session
}

fn named(world: &World, name: &str) -> Entity {
    world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == name)
        .map(|(entity, _)| entity)
        .unwrap_or_else(|| panic!("the lobby has no {name:?}"))
}

fn inside(outer: Rect, inner: Rect) -> bool {
    let slack = Vec2::splat(0.01);
    inner.min.cmpge(outer.min - slack).all() && inner.max.cmple(outer.max + slack).all()
}

fn overlap(a: Rect, b: Rect) -> f32 {
    let both = a.intersection(b).size();
    both.x * both.y
}

/// The page's controls, sized, inside the screen and the panel, apart,
/// a button's label inside it and fitting; answers what a finger takes
/// each by, and the list last.
fn check_page(session: &Headless, laid: &Laid, controls: &[&str], list: &str) -> Vec<Rect> {
    let world = session.world();
    let whole = Rect::new(Vec2::ZERO, laid.screen.css);
    let panel = laid.rect(world, named(world, "Lobby"));
    assert!(inside(whole, panel), "{}: the panel {panel:?}", laid.what());
    let mut boxes = Vec::new();
    for &control in controls {
        let rect = laid.pressable(world, named(world, control));
        let size = rect.size();
        assert!(
            size.min_element() >= FINGER,
            "{}: {control} is {size} CSS pixels",
            laid.what()
        );
        assert!(inside(panel, rect), "{}: {control} {rect:?}", laid.what());
        boxes.push((control, rect));
    }
    let list_box = laid.rect(world, named(world, list));
    assert!(inside(panel, list_box), "{}: {list}", laid.what());
    boxes.push((list, list_box));
    for (i, (a, ra)) in boxes.iter().enumerate() {
        for (b, rb) in &boxes[i + 1..] {
            assert_eq!(overlap(*ra, *rb), 0.0, "{}: {a} over {b}", laid.what());
        }
    }
    for (control, rect) in &boxes[..controls.len()] {
        if world.get::<UiButton>(named(world, control)).is_some() {
            words_fit(session, laid, *rect, &format!("{control} label"), None);
        }
    }
    boxes.into_iter().map(|(_, rect)| rect).collect()
}

/// The text called `part` is inside `outer`, and its words — `words`, or
/// its own — fit across its box. A part that is not there fails.
fn words_fit(session: &Headless, laid: &Laid, outer: Rect, part: &str, words: Option<&str>) {
    let world = session.world();
    let entity = named(world, part);
    let rect = laid.rect(world, entity);
    assert!(inside(outer, rect), "{}: {part} {rect:?}", laid.what());
    let style = world.get::<Text>(entity).expect("a text");
    let text = Text {
        content: words.unwrap_or(&style.content).to_owned(),
        ..style.clone()
    };
    let fonts = session.fonts().expect("the texts' faces");
    let bounds = fanalor_scene::text::shape::bounds(&text, fonts).expect("a face");
    let across = (bounds.max.x - bounds.min.x) * laid.k;
    assert!(
        across <= rect.size().x,
        "{}: {:?} is {across} CSS pixels across a {}-pixel {part}",
        laid.what(),
        text.content,
        rect.size().x
    );
}

/// Every text under the lobby, shown or not, `READABLE` tall at least.
fn texts_readable(world: &World, laid: &Laid) {
    let root = named(world, "Lobby");
    for (entity, text) in world.query::<Text>() {
        if entity == root || hierarchy::ancestors(world, entity).contains(&root) {
            let tall = text.size * laid.k;
            assert!(
                tall >= READABLE,
                "{}: {:?} is {tall} CSS pixels",
                laid.what(),
                world.get::<Name>(entity).map(Name::as_str)
            );
        }
    }
}

/// Shows the room instead of the menu, as a session does.
fn show_room(session: &mut Headless) {
    let world = session.world_mut();
    let (menu, room) = (named(world, "Lobby menu"), named(world, "Lobby room"));
    fanalor_scene::ui::hidden::set_hidden(world, menu, true);
    fanalor_scene::ui::hidden::set_hidden(world, room, false);
}

/// The list's template row shown, and `more` rows of its size after it,
/// as the screen stamps them: the rows, in order.
fn rows(session: &mut Headless, template: &str, more: usize) -> Vec<Entity> {
    let world = session.world_mut();
    let row = named(world, template);
    world.remove::<UiHidden>(row);
    let list = hierarchy::parent_of(world, row).expect("in its list");
    let place = *world.get::<UiRect>(row).expect("placed");
    let mut rows = vec![row];
    for slot in 1..=more {
        let copy = world.spawn();
        world.insert(
            copy,
            UiRect {
                slot: i32::try_from(slot).expect("a few rows"),
                ..place
            },
        );
        hierarchy::set_parent(world, copy, list).expect("a row of the list");
        rows.push(copy);
    }
    rows
}

#[test]
fn a_phone_either_way_and_a_desktop_lay_every_control_out_for_a_finger() {
    let scaling = scaling();
    for screen in [&LANDSCAPE, &PORTRAIT, &DESKTOP] {
        let laid = Laid::new(screen, &scaling);
        let mut session = lobby(screen);
        // The phones lay their shorter side out on 540 points (0.722 CSS
        // pixels a point); the desktop window keeps its own 600.
        if screen.device_pixels > 1.0 {
            assert!((laid.points.min_element() - 540.0).abs() < 0.01);
            assert!((laid.k - 390.0 / 540.0).abs() < 1e-5, "{}", laid.k);
        } else {
            assert_eq!(laid.k, 1.0);
        }
        texts_readable(session.world(), &laid);

        let menu = check_page(&session, &laid, &MENU, "Servers");
        // 72 points: 52 CSS pixels tall on either phone, 72 on the desktop.
        for (control, rect) in MENU.iter().zip(&menu) {
            let tall = rect.size().y;
            assert!(
                (tall - 72.0 * laid.k).abs() < 0.01,
                "{}: {control} {tall}",
                laid.what()
            );
        }
        // A row the search lists is pressed too, and says the longest.
        let servers = menu[MENU.len()];
        let found = rows(&mut session, "Server row", 0)[0];
        let world = session.world();
        let row = laid.rect(world, found);
        assert!(row.size().min_element() >= FINGER, "{row:?}");
        assert!(inside(servers, row), "{}: the row {row:?}", laid.what());
        words_fit(
            &session,
            &laid,
            row,
            "Server label",
            Some(LONGEST_SERVER_NAME),
        );
        words_fit(&session, &laid, row, "Server detail", Some(LONGEST_SERVER));
        let (label, detail) = (named(world, "Server label"), named(world, "Server detail"));
        let apart = overlap(laid.rect(world, label), laid.rect(world, detail));
        assert_eq!(apart, 0.0, "{}: a server's two lines", laid.what());

        show_room(&mut session);
        check_page(&session, &laid, &ROOM, "Players");
        // Four players, the courtyard's most, show whole without scrolling.
        let four = rows(&mut session, "Player row", 3);
        let world = session.world();
        let players = laid.rect(world, named(world, "Players"));
        for (n, &player) in four.iter().enumerate() {
            let row = laid.rect(world, player);
            assert!(inside(players, row), "{}: player {n} {row:?}", laid.what());
        }
        let row = laid.rect(world, four[0]);
        words_fit(&session, &laid, row, "Player label", Some(LONGEST_NAME));
        words_fit(&session, &laid, row, "Player detail", Some(LONGEST_PLAYER));
        let (label, detail) = (named(world, "Player label"), named(world, "Player detail"));
        let apart = overlap(laid.rect(world, label), laid.rect(world, detail));
        assert_eq!(apart, 0.0, "{}: a player's two lines", laid.what());
    }
}

#[test]
fn a_finger_on_a_phone_takes_the_control_under_it() {
    let scaling = scaling();
    for screen in [&LANDSCAPE, &PORTRAIT] {
        let laid = Laid::new(screen, &scaling);
        let mut session = lobby(screen);
        let world = session.world();
        let (name, address) = (named(world, "Name"), named(world, "Address"));
        // Near the corner of the field's box, 2 CSS pixels in: outside the
        // field's own inset box, on its background child.
        let rect = laid.pressable(world, address);
        let at = Vec2::new(rect.max.x - 2.0, rect.min.y + 2.0);
        assert!(!laid.rect(world, address).contains(at));
        assert_eq!(session.controls().focused(), Some(name), "focused at open");
        session.input_mut().on_touch(1, TouchPhase::Started, at);
        session.step(1, 1.0 / 60.0);
        session.input_mut().on_touch(1, TouchPhase::Ended, at);
        session.step(1, 1.0 / 60.0);
        assert_eq!(
            session.controls().focused(),
            Some(address),
            "{}: a finger at {at}",
            laid.what()
        );
    }
}

/// One step of the navigation: `action` pressed for a frame.
fn step_by(session: &mut Headless, action: &str) {
    assert!(session.press(action), "{action} is bound");
    session.step(1, 1.0 / 60.0);
    session.release(action);
    session.step(1, 1.0 / 60.0);
}

#[test]
fn the_arrows_reach_every_control_in_a_browser_too() {
    for browser in [false, true] {
        let mut session = lobby(&LANDSCAPE);
        let world = session.world_mut();
        if browser {
            // As the screen opens in a browser, which can neither listen
            // nor broadcast.
            for button in ["Host", "Find on LAN"] {
                let button = named(world, button);
                world
                    .get_mut::<UiButton>(button)
                    .expect("a button")
                    .disabled = true;
            }
        }
        let [name, host, find, address, join] = MENU.map(|part| Some(named(world, part)));
        // Down the column; then, natively, to Host or Find at the foot (as
        // near as each other under a whole row), which Right and Left
        // swap; in a browser Join is the last.
        let down = if browser {
            vec![address, join, join]
        } else {
            vec![address, join, host]
        };
        assert_eq!(session.controls().focused(), name);
        for want in down {
            step_by(&mut session, "ui_down");
            let got = session.controls().focused();
            let ok = got == want || (want == host && got == find);
            assert!(ok, "browser {browser}: down to {got:?}, not {want:?}");
        }
        if !browser {
            let at = session.controls().focused();
            let other = if at == host { find } else { host };
            let across = if at == host { "ui_right" } else { "ui_left" };
            step_by(&mut session, across);
            assert_eq!(session.controls().focused(), other, "across the foot");
        }
        step_by(&mut session, "ui_up");
        let back = if browser { address } else { join };
        assert_eq!(session.controls().focused(), back, "browser {browser}: up");
        step_by(&mut session, "ui_up");
        step_by(&mut session, "ui_up");
        assert_eq!(session.controls().focused(), name, "browser {browser}: top");
    }
}
