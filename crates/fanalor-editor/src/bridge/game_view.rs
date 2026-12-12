//! The game view through the bridge: `game_view` shows it or the scene
//! view, as the toolbar does, and says where the playing game's screen is —
//! so a tool driving the real pointer (`xdotool`, a test) can aim at the
//! game's HUD.

use fanalor_core::UiFrame;
use serde_json::{json, Value};

use crate::editor::Editor;
use crate::view::ViewMode;

/// Shows the game view or the scene view when `show` says, and answers
/// whether the game view is up, where the viewport was last drawn — the
/// window's physical pixels, and the pixels a HUD point is there — and
/// whether that was the playing game's screen: `false` until a frame of
/// play has drawn the game view.
pub(super) fn apply(editor: &mut Editor, frame: &mut UiFrame<'_>, show: Option<bool>) -> Value {
    if let Some(show) = show {
        let mode = if show {
            ViewMode::Game
        } else {
            ViewMode::Scene
        };
        editor.view.set_mode(mode, frame.camera);
    }
    let shown = editor.view.shown();
    json!({
        "game_view": editor.view.is_game(),
        "viewport": shown.map(|shown| shown.rect),
        "hud_scale": shown.map(|shown| shown.hud_scale),
        "game_screen": shown.is_some_and(|shown| shown.game_screen),
    })
}
