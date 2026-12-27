//! The keys that act on the selection: Delete, Ctrl+D, and the clipboard's
//! Ctrl+C, Ctrl+X and Ctrl+V — or, with the pointer over the timeline, on
//! its clip's keys.
//!
//! Heard only while no text field has the keyboard, as the undo keys are:
//! inside one they edit its text. And only while editing: in Play they are
//! the game's, whose own text fields copy and paste by the same keys
//! (`tick.clipboard`). The clipboard's arrive as egui events rather than
//! keys — egui turns Ctrl+C into `Copy`, Ctrl+X into `Cut`, and Ctrl+V into
//! `Paste` with the clipboard's text — so they are read as such.

use fanalor_core::egui::{Context, Event, Key, KeyboardShortcut, Modifiers};
use fanalor_core::UiFrame;

use crate::editor::Editor;
use crate::play::PlayState;

/// Whether the selection's keys are the editor's this frame.
fn heard(state: PlayState, ctx: &Context) -> bool {
    state == PlayState::Editing && !ctx.egui_wants_keyboard_input()
}

/// Acts on this frame's selection keys, if any were pressed.
pub(crate) fn poll(editor: &mut Editor, ctx: &Context, frame: &mut UiFrame<'_>) {
    if !heard(editor.play.state(), ctx) {
        return;
    }
    let duplicate = KeyboardShortcut::new(Modifiers::COMMAND, Key::D);
    let (delete, duplicate, events) = ctx.input_mut(|input| {
        (
            input.consume_key(Modifiers::NONE, Key::Delete),
            input.consume_shortcut(&duplicate),
            input.events.clone(),
        )
    });
    // Over the timeline, the keys are its clip's.
    if editor.timeline.has_keys(ctx, false) {
        for event in events {
            match event {
                Event::Copy => {
                    editor.timeline.copy_keys(frame.animation_clips);
                }
                Event::Cut => {
                    editor.timeline.cut_keys(frame.animation_clips);
                }
                Event::Paste(_) => {
                    editor.timeline.paste_keys(frame.animation_clips);
                }
                _ => {}
            }
        }
        if delete {
            editor.timeline.delete_key(frame.animation_clips);
        }
        return;
    }
    for event in events {
        match event {
            Event::Copy => crate::clipboard::copy_selection(editor, ctx, frame),
            Event::Cut => {
                crate::clipboard::copy_selection(editor, ctx, frame);
                crate::delete::selection(editor, frame);
            }
            Event::Paste(text) => crate::clipboard::paste_text(editor, frame, &text),
            _ => {}
        }
    }
    if duplicate {
        crate::clipboard::duplicate(editor, frame);
    }
    if delete {
        crate::delete::selection(editor, frame);
    }
}

#[cfg(test)]
mod tests {
    use fanalor_core::egui::{RawInput, TextEdit};

    use super::*;

    /// Whether the keys are the editor's after two frames of `state`, a
    /// text box of its own having the keyboard or not.
    fn after(state: PlayState, in_a_box: bool) -> bool {
        let ctx = Context::default();
        let mut text = String::new();
        for _ in 0..2 {
            let _ = ctx.run_ui(RawInput::default(), |ui| {
                let field = ui.add(TextEdit::singleline(&mut text));
                if in_a_box {
                    field.request_focus();
                }
            });
        }
        heard(state, &ctx)
    }

    /// Ctrl+C and Ctrl+V in Play are the game's text field's: the editor's
    /// entities are neither copied over its text nor pasted by it.
    #[test]
    fn the_selection_s_keys_are_the_editor_s_only_while_it_edits() {
        assert!(after(PlayState::Editing, false));
        assert!(!after(PlayState::Editing, true), "the box's text");
        for state in [PlayState::Playing, PlayState::Paused] {
            assert!(!after(state, false), "{state:?}");
        }
    }
}
