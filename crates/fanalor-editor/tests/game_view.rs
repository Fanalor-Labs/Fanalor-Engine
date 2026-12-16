//! The game view is the game's screen (stage 167), on the platformer's
//! first level: while editing, its Save button draws its face at rest, not
//! its white sprite; while playing on the game view, the real pointer
//! moved over the button — by `xdotool`, through the X server, egui and the
//! loop as a person's would — turns it to its hovered colour.
//!
//! Launches the editor, so it needs a display, a GPU adapter and, for the
//! pointer, `xdotool`; ignored by default. Under Xvfb with a software
//! Vulkan driver:
//!
//!   xvfb-run -a cargo test -p fanalor-editor --test game_view -- --ignored
//!
//! The level is opened without the platformer's library: the controls, the
//! faces and the hover are the engine's, and the game's own components ride
//! along unread. And a click on the courtyard's TV in play
//! (`game_view/courtyard_tv.rs`, stage 178).
//!
//! The display has one pointer, so the two checks take turns.

mod common;
#[path = "game_view/courtyard_tv.rs"]
mod courtyard_tv;

use std::path::Path;
use std::process::Command as Process;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::Engine;
use common::{call, launch_on, project_with, wait_for, Editor};
use fanalor_bridge::{BridgeClient, Command};
use fanalor_scene::{Sprite2D, UiButton};
use fanalor_testkit::Scratch;

const SAVE: &str = "Save button";

/// Held by each check for its whole run: the display's one pointer.
static POINTER: Mutex<()> = Mutex::new(());

/// The Save button's rect on the screen, in HUD points: top-left anchored
/// at (16, 68) to (126, 102) in `scenes/platformer.ron`.
const SAVE_MIN: [f32; 2] = [16.0, 68.0];
const SAVE_MAX: [f32; 2] = [126.0, 102.0];

/// Its faces, as the level authors them.
const NORMAL: [f32; 3] = [0.2, 0.22, 0.28];
const HOVERED: [f32; 3] = [0.3, 0.34, 0.44];

/// A project holding the platformer's first level and what it names.
fn platformer(name: &str) -> (Scratch, std::path::PathBuf) {
    let engine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let level = std::fs::read_to_string(engine.join("scenes/platformer.ron")).expect("the level");
    let (dir, assets) = project_with(name, &level);
    for file in [
        "prefabs/coin.ron",
        "sprites/coin.png",
        "sprites/coin.atlas.ron",
        "sprites/ground.png",
        "sprites/ground.atlas.ron",
        "sprites/ramps.png",
        "sprites/ramps.atlas.ron",
        "audio/coin.wav",
    ] {
        let to = assets.join(file);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("folders");
        std::fs::copy(engine.join(file), &to).expect("copied");
    }
    (dir, assets)
}

fn launch(assets: &Path) -> (Editor, BridgeClient) {
    let (editor, mut client) = launch_on(assets, Some("scenes/box.ron"));
    wait_for(&mut client, SAVE);
    (editor, client)
}

fn screenshot(client: &mut BridgeClient) -> image::RgbaImage {
    let answer = call(client, Command::Screenshot);
    let png = base64::engine::general_purpose::STANDARD
        .decode(answer["png_base64"].as_str().expect("a png"))
        .expect("base64");
    image::load_from_memory(&png).expect("a png").to_rgba8()
}

/// Where the viewport is and its HUD scale, once a frame has drawn it —
/// as the game's screen, when `game_screen`.
fn viewport(client: &mut BridgeClient, game_screen: bool) -> ([f32; 4], f32) {
    let start = Instant::now();
    loop {
        let answer = call(client, Command::GameView { show: None });
        if answer["game_screen"] == game_screen {
            if let (Some(rect), Some(scale)) = (
                serde_json::from_value::<[f32; 4]>(answer["viewport"].clone()).ok(),
                answer["hud_scale"].as_f64(),
            ) {
                return (rect, scale as f32);
            }
        }
        assert!(start.elapsed() < common::WAIT, "no viewport: {answer}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The Save button's centre in the viewport's pixels.
fn save_centre(scale: f32) -> [f32; 2] {
    [
        (SAVE_MIN[0] + SAVE_MAX[0]) / 2.0 * scale,
        (SAVE_MIN[1] + SAVE_MAX[1]) / 2.0 * scale,
    ]
}

/// The Save button's `Sprite2D` colour, as the live world has it.
fn save_colour(client: &mut BridgeClient) -> [f32; 3] {
    let read = call(client, Command::Read);
    let sprite = read["entities"]
        .as_array()
        .expect("entities")
        .iter()
        .find(|e| e["name"] == SAVE)
        .and_then(|e| e["components"][Sprite2D::NAME].as_str())
        .unwrap_or_else(|| panic!("the Save button has a Sprite2D: {read}"))
        .to_owned();
    let start = sprite.find("color:(").expect("a colour") + "color:(".len();
    let numbers: Vec<f32> = sprite[start..]
        .split(')')
        .next()
        .expect("closed")
        .split(',')
        .map(|n| n.trim().parse().expect("a number"))
        .collect();
    [numbers[0], numbers[1], numbers[2]]
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
}

/// The largest difference of `a` from `b` over red, green and blue.
fn off_by(a: image::Rgba<u8>, b: image::Rgba<u8>) -> u8 {
    (0..3).map(|i| a.0[i].abs_diff(b.0[i])).max().unwrap_or(0)
}

/// The X window the editor `pid` opened.
fn window_of(pid: u32) -> String {
    let start = Instant::now();
    loop {
        let found = Process::new("xdotool")
            .args(["search", "--onlyvisible", "--pid", &pid.to_string()])
            .output()
            .expect("xdotool runs: install it (apt-get install xdotool)");
        let text = String::from_utf8_lossy(&found.stdout).into_owned();
        if let Some(window) = text.lines().last() {
            return window.trim().to_owned();
        }
        assert!(start.elapsed() < common::WAIT, "no window for {pid}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// The Save button's centre in the viewport as last drawn: `scale` HUD
/// pixels a point.
fn centre_pixel(client: &mut BridgeClient, scale: f32) -> image::Rgba<u8> {
    // A few frames after what came before, so the shot shows it.
    std::thread::sleep(Duration::from_millis(300));
    let [x, y] = save_centre(scale);
    *screenshot(client).get_pixel(x as u32, y as u32)
}

/// One editor for both checks: two would share the display's one pointer.
#[test]
#[ignore = "launches the editor: needs a display, a GPU adapter and xdotool"]
fn the_save_button_rests_while_editing_and_hovers_under_the_pointer_in_play() {
    let _pointer = POINTER.lock().unwrap_or_else(|e| e.into_inner());
    let (_project, assets) = platformer("game-view");
    let (editor, mut client) = launch(&assets);

    // Editing: its face at rest, not its white sprite. The label off the
    // button's centre first, so the centre is the face.
    call(
        &mut client,
        Command::Delete {
            entity: format!("{SAVE}/Save label"),
        },
    );
    let (_, scale) = viewport(&mut client, false);
    let at_rest = centre_pixel(&mut client, scale);
    assert_eq!(
        save_colour(&mut client),
        [1.0; 3],
        "drawn at rest, its sprite not written"
    );

    // Playing on the game view: the real pointer over the button.
    call(&mut client, Command::GameView { show: Some(true) });
    call(&mut client, Command::Play);
    let ([left, top, ..], scale) = viewport(&mut client, true);
    let [x, y] = save_centre(scale);
    let (x, y) = ((left + x).round(), (top + y).round());
    let window = window_of(editor.pid());
    let moved = Process::new("xdotool")
        .args([
            "mousemove",
            "--window",
            &window,
            &x.to_string(),
            &y.to_string(),
        ])
        .status()
        .expect("xdotool runs");
    assert!(moved.success(), "the pointer moved");
    let start = Instant::now();
    let mut colour = save_colour(&mut client);
    while !near(colour, HOVERED) && start.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(50));
        colour = save_colour(&mut client);
    }
    assert!(
        near(colour, HOVERED),
        "within 2 s of the pointer at ({x}, {y}), the Save button reads {colour:?}\n{}",
        editor.log()
    );
    call(&mut client, Command::Stop);

    // The rest face as a plain sprite draws it — the button's colour
    // written in, the button taken off — against the edit-mode centre.
    call(&mut client, Command::GameView { show: Some(false) });
    call(
        &mut client,
        Command::ComponentRemove {
            entity: SAVE.to_owned(),
            component: UiButton::NAME.to_owned(),
        },
    );
    call(
        &mut client,
        Command::ComponentSet {
            entity: SAVE.to_owned(),
            component: Sprite2D::NAME.to_owned(),
            ron: format!(
                "(color:({},{},{},1.0),sort_order:0,texture:None,atlas:None,frame:0,region:None,flip_x:false,flip_y:false,pixels_per_unit:None)",
                NORMAL[0], NORMAL[1], NORMAL[2]
            ),
        },
    );
    let (_, scale) = viewport(&mut client, false);
    let face = centre_pixel(&mut client, scale);
    assert!(
        off_by(at_rest, face) <= 4,
        "the Save button's centre {at_rest:?} is its face at rest {face:?}\n{}",
        editor.log()
    );
    let white = image::Rgba([255, 255, 255, 255]);
    assert!(
        off_by(at_rest, white) > 100,
        "not its white sprite: {at_rest:?}"
    );
}

#[test]
#[ignore = "launches the editor: needs a display, a GPU adapter and xdotool"]
fn a_click_on_the_courtyards_tv_in_play_clicks_it_once() {
    let _pointer = POINTER.lock().unwrap_or_else(|e| e.into_inner());
    courtyard_tv::a_click_on_the_tv_in_play_clicks_it_once();
}
