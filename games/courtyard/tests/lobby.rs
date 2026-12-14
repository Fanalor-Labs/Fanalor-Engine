//! The lobby screen (`-- --lobby`, `?lobby`) laid out on a phone held
//! either way and on a desktop window, headless: every control a finger
//! presses at least 48 CSS pixels (Material's 48 dp, past Apple's 44 pt)
//! both ways, inside the screen, none over another, its label inside it,
//! and no text under 12 CSS pixels; a finger on a control takes it.
//!
//! The phones are 844 × 390 and 390 × 844 CSS pixels at three device
//! pixels each. The UI's points do not depend on the device pixels
//! (`UiScaling` lays the shorter side out on 540 points either way), so
//! the headless screen is the CSS pixels at one pixel each: the same
//! layout, and a finger placed in CSS pixels.

use std::path::Path;

use courtyard::{Courtyard, Pilot, Session, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::input::TouchPhase;
use fanalor_core::{App, Headless, WindowConfig};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::ui::Rect;
use fanalor_scene::{hierarchy, Name, Text, UiHidden, UiLayout, UiScaling};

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

impl Screen {
    /// CSS pixels per UI point: the engine's rule for the device's pixels
    /// at its scale factor, back in CSS pixels.
    fn css_per_point(&self) -> f32 {
        let pixels = self.css * self.device_pixels;
        UiScaling::default().pixels_per_point(pixels, self.device_pixels) / self.device_pixels
    }

    /// The screen in UI points.
    fn points(&self) -> Vec2 {
        self.css / self.css_per_point()
    }
}

/// The courtyard opened on its lobby screen, on `screen`.
fn lobby(screen: &Screen) -> Headless {
    let app = App::new(WindowConfig::default())
        .with_asset_root(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
        .with_game(Courtyard::new(Session::Menu, Pilot::Keys));
    let scene = AssetPath::new(FIRST_SCENE).expect("a valid path");
    let mut session = Headless::open(app, &scene)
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

/// `entity`'s box on `screen`, in CSS pixels.
fn css_rect(world: &World, screen: &Screen, entity: Entity) -> Rect {
    let rect = UiLayout::from_world(world, screen.points())
        .rect(entity)
        .expect("laid out");
    let k = screen.css_per_point();
    Rect::new(rect.min * k, rect.max * k)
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
/// their labels inside them and fitting; answers their boxes.
fn check_page(session: &Headless, screen: &Screen, controls: &[&str], list: &str) -> Vec<Rect> {
    let world = session.world();
    let whole = Rect::new(Vec2::ZERO, screen.css);
    let panel = css_rect(world, screen, named(world, "Lobby"));
    assert!(inside(whole, panel), "{}: the panel {panel:?}", screen.what);
    let mut boxes = Vec::new();
    for &control in controls {
        let rect = css_rect(world, screen, named(world, control));
        let size = rect.size();
        assert!(
            size.min_element() >= FINGER,
            "{}: {control} is {size} CSS pixels",
            screen.what
        );
        assert!(inside(panel, rect), "{}: {control} {rect:?}", screen.what);
        boxes.push((control, rect));
    }
    let list_box = css_rect(world, screen, named(world, list));
    assert!(inside(panel, list_box), "{}: {list}", screen.what);
    boxes.push((list, list_box));
    for (i, (a, ra)) in boxes.iter().enumerate() {
        for (b, rb) in &boxes[i + 1..] {
            assert_eq!(overlap(*ra, *rb), 0.0, "{}: {a} over {b}", screen.what);
        }
    }
    for &control in controls {
        label_fits(session, screen, control);
    }
    boxes.into_iter().map(|(_, rect)| rect).collect()
}

/// `control`'s label, if it has one, is inside it and its words fit
/// across it.
fn label_fits(session: &Headless, screen: &Screen, control: &str) {
    let world = session.world();
    let label_name = format!("{control} label");
    let Some(label) = world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == label_name)
        .map(|(entity, _)| entity)
    else {
        return;
    };
    let outer = css_rect(world, screen, named(world, control));
    let rect = css_rect(world, screen, label);
    assert!(inside(outer, rect), "{}: {label_name}", screen.what);
    let text = world.get::<Text>(label).expect("a label is a text");
    let fonts = session.fonts().expect("the texts' faces");
    let bounds = fanalor_scene::text::shape::bounds(text, fonts).expect("a face");
    let words = (bounds.max.x - bounds.min.x) * screen.css_per_point();
    assert!(
        words <= rect.size().x,
        "{}: {:?} is {words} CSS pixels across a {}-pixel label",
        screen.what,
        text.content,
        rect.size().x
    );
}

/// Every text under the lobby, shown or not, `READABLE` tall at least.
fn texts_readable(world: &World, screen: &Screen) {
    let root = named(world, "Lobby");
    for (entity, text) in world.query::<Text>() {
        if entity == root || hierarchy::ancestors(world, entity).contains(&root) {
            let tall = text.size * screen.css_per_point();
            assert!(
                tall >= READABLE,
                "{}: {:?} is {tall} CSS pixels",
                screen.what,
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

#[test]
fn a_phone_either_way_and_a_desktop_lay_every_control_out_for_a_finger() {
    for screen in [&LANDSCAPE, &PORTRAIT, &DESKTOP] {
        let mut session = lobby(screen);
        // The shorter side is 540 points on the phones (0.722 CSS pixels
        // a point), the window's own 600 on the desktop.
        let k = screen.css_per_point();
        if screen.device_pixels > 1.0 {
            assert!((screen.points().min_element() - 540.0).abs() < 0.01);
            assert!((k - 390.0 / 540.0).abs() < 1e-5, "{k}");
        } else {
            assert_eq!(k, 1.0);
        }
        texts_readable(session.world(), screen);

        let menu = check_page(&session, screen, &MENU, "Servers");
        // 72 points: 52 CSS pixels tall on either phone, 72 on the desktop.
        let tall = menu[1].size().y;
        assert!((tall - 72.0 * k).abs() < 0.01, "{}: {tall}", screen.what);
        // A row the search lists is pressed too: the template, shown.
        let world = session.world_mut();
        let row = named(world, "Server row");
        world.remove::<UiHidden>(row);
        let found = css_rect(session.world(), screen, row);
        assert!(found.size().min_element() >= FINGER, "{found:?}");
        let servers = menu[MENU.len()];
        assert!(inside(servers, found), "{}: the row {found:?}", screen.what);
        label_fits(&session, screen, "Server row");
        session.world_mut().insert(row, UiHidden);

        show_room(&mut session);
        check_page(&session, screen, &ROOM, "Players");
        // Four players, the courtyard's most, show without scrolling.
        let world = session.world();
        let players = css_rect(world, screen, named(world, "Players"));
        let row = world
            .get::<fanalor_scene::UiRect>(named(world, "Player row"))
            .expect("placed");
        let row = (row.offset_max.y - row.offset_min.y) * k;
        assert!(
            players.size().y >= 4.0 * row + 3.0 * 4.0 * k + 8.0 * k,
            "{}: {} for four rows of {row}",
            screen.what,
            players.size().y
        );
    }
}

#[test]
fn a_finger_on_a_phone_takes_the_control_under_it() {
    for screen in [&LANDSCAPE, &PORTRAIT] {
        let mut session = lobby(screen);
        let world = session.world();
        let (name, address) = (named(world, "Name"), named(world, "Address"));
        assert_eq!(session.controls().focused(), Some(name), "focused at open");
        let rect = css_rect(world, screen, address);
        // Near the field's top-right corner, inside by 2 CSS pixels.
        let at = Vec2::new(rect.max.x - 2.0, rect.min.y + 2.0);
        session.input_mut().on_touch(1, TouchPhase::Started, at);
        session.step(1, 1.0 / 60.0);
        session.input_mut().on_touch(1, TouchPhase::Ended, at);
        session.step(1, 1.0 / 60.0);
        assert_eq!(
            session.controls().focused(),
            Some(address),
            "{}: a finger at {at}",
            screen.what
        );
    }
}
