//! Courtyard as a build: its first scene, its game, a window.
//!
//! `cargo run -p courtyard` plays it alone: WASD or the left stick walks,
//! Shift runs, the mouse (once a click has held the cursor) or the right
//! stick turns the camera, `E` tags, Escape lets the cursor go. `--
//! --lobby` opens the lobby screen: host, find a match on the LAN, join
//! one by address. `-- --host` hosts a match others join (UDP 7777 for
//! native players, WebSocket 7778 for browsers, found on the LAN by probes
//! on 7779); `-- --join udp://HOST:7777` joins one. In a browser `?lobby`
//! opens the lobby screen and `?join=ws://HOST:7778` joins at once.
//! `--bot` (`?bot` on a page) lets a bot walk, tag and ready up, for a
//! test. `cargo xtask dist --manifest games/courtyard/build.ron` packages
//! it with its server, and `--web` for a browser.

// A packaged build is double-clicked: no console behind the game in
// release, and the log in `log.txt` beside it. Debug builds keep the
// terminal they were run from.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    fanalor_core::logging::init(cfg!(not(debug_assertions)));
    // Natively at once; in a browser once the game's pack has arrived.
    fanalor_core::when_assets_ready(courtyard::start);
}
