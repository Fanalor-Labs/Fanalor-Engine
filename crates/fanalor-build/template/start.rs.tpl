//! The game as a build runs it: its first scene, its game, a window.
//! `main.rs` starts it on a desktop and on a page, and the system on
//! Android, where this library is the whole app.

use fanalor_assets::AssetPath;
use fanalor_core::{App, WindowConfig};

use crate::{ {{type}}, FIRST_SCENE};

fanalor_core::android_main!(start);

/// Opens the window and plays until it closes.
pub fn start() -> Result<(), String> {
    let scene = AssetPath::new(FIRST_SCENE).map_err(|e| e.to_string())?;
    let mut app = App::new(WindowConfig::new("{{title_literal}}"))
        .with_game_name("{{title_literal}}")
        .with_game({{type}});
    app.load_scene(&scene);
    app.with_simulation().run();
    Ok(())
}
