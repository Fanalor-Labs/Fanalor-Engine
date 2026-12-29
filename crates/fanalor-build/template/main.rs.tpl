//! {{title}} as a build: its first scene, its game, a window.
//!
//! `cargo run -p {{package}}` runs it; `cargo xtask dist --manifest
//! {{game_dir}}/build.ron` packages it, and `--web` for a browser.

// A packaged build is double-clicked: no console behind the game in
// release, and the log in `log.txt` beside it. Debug builds keep the
// terminal they were run from.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    fanalor_core::logging::init(cfg!(not(debug_assertions)));
    // Natively at once; in a browser once the game's pack has arrived.
    fanalor_core::when_assets_ready({{crate}}::start);
}
