//! The game's cursor in the game view, while playing: handed to the game
//! on a click when the game asks for it — locked, confined or hidden — and
//! taken back on Escape while the game keeps running, as Unity's Game view
//! does. Pausing, stopping, another view or the editor losing the focus
//! take it back too, and a click is needed to hand it over again: a playing
//! game can never keep the editor's cursor.

use fanalor_core::egui::{self, CursorIcon, Key, Ui};
use fanalor_core::UiFrame;

/// What decides, one frame, whether the game holds the cursor.
#[derive(Debug, Clone, Copy, Default)]
struct Moment {
    /// The editor is playing, not paused or editing.
    playing: bool,
    /// The game asks for the cursor: held or hidden.
    wants: bool,
    /// The game view was clicked.
    clicked: bool,
    /// Escape went down.
    escape: bool,
    /// The editor's window has the focus, and kept it since the last frame.
    focused: bool,
}

/// Whether the game holds the cursor this frame, given whether it did the
/// last.
fn holds(was: bool, now: Moment) -> bool {
    if !now.playing || !now.wants || !now.focused || now.escape {
        return false;
    }
    was || now.clicked
}

/// Whether the window lost the focus since the last frame — perhaps to
/// have it back already, which [`egui::InputState::focused`] alone does not
/// show.
fn lost_focus(events: &[egui::Event]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, egui::Event::WindowFocused(false)))
}

/// One frame of the game view's cursor: handed over on a click, taken back
/// on Escape, and hidden while held if the game hides it.
pub(super) fn update(playing: bool, ui: &mut Ui, frame: &mut UiFrame<'_>, scene: &egui::Response) {
    let id = scene.id.with("play cursor");
    let now_frame = ui.ctx().cumulative_frame_nr();
    // Held last frame (or earlier this one) only if the game view was shown
    // then: one shown again after another view starts let go of.
    let was = ui
        .data(|d| d.get_temp::<u64>(id))
        .is_some_and(|held| held + 1 >= now_frame);
    let now = Moment {
        playing,
        wants: frame.game_wants_cursor(),
        clicked: scene.clicked(),
        escape: ui.input(|i| i.key_pressed(Key::Escape)),
        // Lost and back since the last frame is lost: the hold goes with it.
        focused: ui.input(|i| i.focused && !lost_focus(&i.raw.events)),
    };
    if !holds(was, now) {
        ui.data_mut(|d| d.remove::<u64>(id));
        return;
    }
    frame.capture_game_cursor();
    if !frame.game_cursor_visible() {
        ui.ctx().set_cursor_icon(CursorIcon::None);
    }
    ui.data_mut(|d| d.insert_temp(id, now_frame));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing() -> Moment {
        Moment {
            playing: true,
            wants: true,
            focused: true,
            ..Moment::default()
        }
    }

    #[test]
    fn a_click_hands_the_cursor_over_and_it_stays() {
        assert!(!holds(false, playing()), "not before a click");
        let click = Moment {
            clicked: true,
            ..playing()
        };
        assert!(holds(false, click));
        assert!(holds(true, playing()), "kept with no click");
    }

    #[test]
    fn escape_takes_it_back_and_a_click_hands_it_over_again() {
        let escape = Moment {
            escape: true,
            ..playing()
        };
        assert!(!holds(true, escape));
        assert!(!holds(false, playing()), "not again by itself");
        let click = Moment {
            clicked: true,
            ..playing()
        };
        assert!(holds(false, click));
    }

    #[test]
    fn the_focus_lost_and_back_within_a_frame_takes_it_back() {
        let away_and_back = [
            egui::Event::WindowFocused(false),
            egui::Event::WindowFocused(true),
        ];
        assert!(lost_focus(&away_and_back));
        assert!(!lost_focus(&[egui::Event::WindowFocused(true)]));
        let back = Moment {
            focused: !lost_focus(&away_and_back),
            ..playing()
        };
        assert!(!holds(true, back), "not kept across the round trip");
    }

    #[test]
    fn a_game_cannot_keep_it() {
        let held = |now: Moment| holds(true, now);
        let click = |now: Moment| {
            holds(
                false,
                Moment {
                    clicked: true,
                    ..now
                },
            )
        };
        let paused = Moment {
            playing: false,
            ..playing()
        };
        let unfocused = Moment {
            focused: false,
            ..playing()
        };
        let not_asked = Moment {
            wants: false,
            ..playing()
        };
        for (name, now) in [
            ("paused", paused),
            ("unfocused", unfocused),
            ("let go", not_asked),
        ] {
            assert!(!held(now), "{name}: taken back");
            assert!(!click(now), "{name}: a click does not hand it over");
        }
    }
}
