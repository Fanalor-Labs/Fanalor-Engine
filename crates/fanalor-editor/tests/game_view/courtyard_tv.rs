//! Stage 178 in the editor: in play on the game view, the real pointer
//! clicked — by `xdotool`, through the X server, egui and the loop — on
//! the courtyard's TV gives one `Click` on its `Pickable` collider. The
//! courtyard's scene is opened without its library: the click is the
//! engine's, counted in the log its debug line writes.

use std::path::Path;
use std::process::Command as Process;
use std::time::{Duration, Instant};

use fanalor_bridge::Command;
use fanalor_scene::{CameraFollow3D, Transform3D};

use super::common::{call, launch_logging, project_with, wait_for};
use super::{viewport, window_of};

/// The TV's collider, as the level names it, and the log line its click
/// writes (`app/pointer3d.rs`, `pick_pointers_3d`).
///
/// A coupling to the text of a debug line, on purpose and only here: no
/// bridge command reports pointer events (a query for them is Not yet in
/// decision 178), and the courtyard's own reaction needs its library,
/// which this scene is opened without. Change that line's format and this
/// test fails, which is its point: it says which line it counts.
const CLICKED: &str = "pointer Mouse: Click(Left) on TV_01";

/// Copies the folder `from` into `to`, whole.
fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for entry in std::fs::read_dir(from).expect("readable") {
        let entry = entry.expect("an entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("a type").is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("copied");
        }
    }
}

/// How many clicks on the TV the editor has logged.
fn clicks(log: &str) -> usize {
    log.lines().filter(|line| line.contains(CLICKED)).count()
}

pub(super) fn a_click_on_the_tv_in_play_clicks_it_once() {
    let (_project, assets) = project_with("game-view-tv", "");
    let courtyard = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/courtyard/assets");
    copy_folder(&courtyard, &assets);
    let (editor, mut client) = launch_logging(
        &assets,
        Some("scenes/main.ron"),
        "info,fanalor_core::app::pointer3d=debug",
    );
    wait_for(&mut client, "Camera");
    // The yard's camera, off its player (none without the library), stood
    // before the screen — which faces −X at (11.39, 1.6, 4.0) — looking at
    // it down −Z turned to +X: the TV fills the middle of the picture.
    call(
        &mut client,
        Command::ComponentRemove {
            entity: "Camera".to_owned(),
            component: CameraFollow3D::NAME.to_owned(),
        },
    );
    call(
        &mut client,
        Command::ComponentSet {
            entity: "Camera".to_owned(),
            component: Transform3D::NAME.to_owned(),
            ron: "(translation:(8.99,1.6,4.0),rotation:(0.0,-0.70710677,0.0,0.70710677),scale:(1.0,1.0,1.0))".to_owned(),
        },
    );
    call(&mut client, Command::GameView { show: Some(true) });
    call(&mut client, Command::Play);
    let ([left, top, width, height], _) = viewport(&mut client, true);
    let (x, y) = ((left + width / 2.0).round(), (top + height / 2.0).round());
    let window = window_of(editor.pid());
    let clicked = Process::new("xdotool")
        .args([
            "mousemove",
            "--window",
            &window,
            &x.to_string(),
            &y.to_string(),
            "sleep",
            "0.3",
            "click",
            "1",
        ])
        .status()
        .expect("xdotool runs");
    assert!(clicked.success(), "the pointer clicked");
    let start = Instant::now();
    while clicks(&editor.log()) == 0 && start.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(100));
    }
    // A few frames more: a second click would have come by now.
    std::thread::sleep(Duration::from_millis(500));
    let log = editor.log();
    assert_eq!(
        clicks(&log),
        1,
        "one click on the TV at ({x}, {y}) of the game view\n{log}"
    );
    call(&mut client, Command::Stop);
}
