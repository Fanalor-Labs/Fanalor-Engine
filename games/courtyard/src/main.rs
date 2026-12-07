//! Courtyard as a build: its first scene, its game, a window.
//!
//! `cargo run -p courtyard` plays it: WASD or the left stick walks, Shift
//! runs, the mouse (once a click has held the cursor) or the right stick
//! turns the camera, Escape lets the cursor go. `cargo xtask dist
//! --manifest games/courtyard/build.ron` packages it, and `--web` for a
//! browser.

// A packaged build is double-clicked: no console behind the game in
// release, and the log in `log.txt` beside it. Debug builds keep the
// terminal they were run from.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use courtyard::{Courtyard, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::{App, WindowConfig};

fn main() {
    fanalor_core::logging::init(cfg!(not(debug_assertions)));
    // Natively at once; in a browser once the game's pack has arrived.
    fanalor_core::when_assets_ready(start);
}

fn start() -> Result<(), String> {
    let scene = AssetPath::new(FIRST_SCENE).map_err(|e| e.to_string())?;
    let mut app = App::new(WindowConfig {
        title: "Courtyard".into(),
        ..Default::default()
    })
    .with_game_name("Courtyard")
    .with_game(Courtyard::default());
    app.load_scene(&scene);
    app.with_simulation().run();
    Ok(())
}
