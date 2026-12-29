use fanalor_ecs::World;
use fanalor_render::glam::Vec2;

use super::*;
use crate::ui::{UiControls, UiInput, UiLayout, UiRect};

/// A clipboard in memory that counts its reads and can refuse a copy.
#[derive(Default)]
struct Board {
    text: Option<String>,
    /// Whether `text` came as a secret.
    secret: bool,
    refuses: bool,
    reads: usize,
}

impl Board {
    fn holding(text: &str) -> Self {
        Self {
            text: Some(text.to_owned()),
            ..Self::default()
        }
    }
}

impl UiClipboard for Board {
    fn text(&mut self) -> Option<String> {
        self.reads += 1;
        self.text.clone()
    }

    fn set_text(&mut self, text: &str) -> bool {
        if !self.refuses {
            self.text = Some(text.to_owned());
            self.secret = false;
        }
        !self.refuses
    }

    fn set_secret_text(&mut self, text: &str) -> bool {
        self.secret = self.set_text(text);
        self.secret
    }
}

/// `field` after `key`, with nothing else typed.
fn press(field: &mut UiTextField, board: &mut Board, key: ClipboardKey) -> Edited {
    let mut keys = ClipboardKeys::default();
    keys.press(key, &TextInput::default());
    field.take_with_clipboard(
        &TextInput::default(),
        &mut ClipboardInput::new(&keys, board),
        Privacy::Open,
        &|_| None,
    )
}

/// `text` with the characters `from..to` selected.
fn selecting(text: &str, from: usize, to: usize) -> UiTextField {
    let mut field = UiTextField::with_text(text);
    field.place_caret(from, false);
    field.place_caret(to, true);
    field
}

#[test]
fn a_paste_replaces_the_selection_and_changes_the_field() {
    let mut field = selecting("join HERE now", 5, 9);
    let edited = press(
        &mut field,
        &mut Board::holding("señal"),
        ClipboardKey::Paste,
    );
    assert_eq!(field.text, "join señal now");
    assert_eq!((field.caret, field.anchor), (10, 10));
    assert!(edited.changed && !edited.submitted);
}

#[test]
fn a_paste_keeps_to_max_chars_counting_what_the_selection_gives_back() {
    let mut field = selecting("abcdef", 1, 3);
    field.max_chars = Some(6);
    press(
        &mut field,
        &mut Board::holding("12345"),
        ClipboardKey::Paste,
    );
    assert_eq!(field.text, "a12def");
    let full = press(&mut field, &mut Board::holding("x"), ClipboardKey::Paste);
    assert!(!full.changed, "no room: nothing changed");
}

#[test]
fn a_paste_is_one_line_and_never_submits() {
    let mut field = UiTextField::default();
    let edited = press(
        &mut field,
        &mut Board::holding("fan://\r\nin\tvi\u{2028}te\u{0}\n"),
        ClipboardKey::Paste,
    );
    assert_eq!(field.text, "fan://invite");
    assert!(!edited.submitted, "its newline is no Enter");
}

#[test]
fn a_paste_with_nothing_to_type_leaves_the_selection() {
    let mut field = selecting("abc", 0, 3);
    for mut board in [Board::default(), Board::holding("\n")] {
        let edited = press(&mut field, &mut board, ClipboardKey::Paste);
        assert_eq!(edited, Edited::default());
        assert_eq!(field.selected(), "abc");
    }
}

#[test]
fn a_very_long_paste_is_cut_unless_the_field_says_how_much_it_takes() {
    let long = "ñ".repeat(MAX_PASTE + 10);
    let mut field = UiTextField::default();
    press(&mut field, &mut Board::holding(&long), ClipboardKey::Paste);
    assert_eq!(field.text.chars().count(), MAX_PASTE);

    let mut roomy = UiTextField {
        max_chars: Some(MAX_PASTE + 5),
        ..UiTextField::default()
    };
    press(&mut roomy, &mut Board::holding(&long), ClipboardKey::Paste);
    assert_eq!(roomy.text.chars().count(), MAX_PASTE + 5);
}

#[test]
fn copy_leaves_the_field_and_cut_takes_the_selection_out() {
    let mut board = Board::default();
    let mut field = selecting("hello", 1, 3);
    assert_eq!(
        press(&mut field, &mut board, ClipboardKey::Copy),
        Edited::default()
    );
    assert_eq!(board.text.as_deref(), Some("el"));
    assert_eq!(field.selected(), "el");

    let mut board = Board::default();
    assert!(press(&mut field, &mut board, ClipboardKey::Cut).changed);
    assert_eq!(board.text.as_deref(), Some("el"));
    assert_eq!(field.text, "hlo");
}

#[test]
fn with_nothing_selected_the_clipboard_keeps_what_it_had() {
    let mut board = Board::holding("kept");
    let mut field = UiTextField::with_text("hello");
    field.place_caret(0, false);
    press(&mut field, &mut board, ClipboardKey::Copy);
    assert!(!press(&mut field, &mut board, ClipboardKey::Cut).changed);
    assert_eq!(field.text, "hello");
    // Shift+Delete is then a Delete.
    assert!(press(&mut field, &mut board, ClipboardKey::CutOrDelete).changed);
    assert_eq!(field.text, "ello");
    assert_eq!(board.text.as_deref(), Some("kept"));
}

#[test]
fn a_cut_the_clipboard_refuses_loses_nothing() {
    for key in [ClipboardKey::Cut, ClipboardKey::CutOrDelete] {
        let mut board = Board {
            refuses: true,
            ..Board::default()
        };
        let mut field = selecting("hello", 0, 5);
        assert!(!press(&mut field, &mut board, key).changed);
        assert_eq!(field.text, "hello");
    }
}

#[test]
fn a_frame_s_keys_apply_in_the_order_they_were_pressed() {
    // One slow frame: "ab", Ctrl+A, Ctrl+X, "c", Ctrl+V, "d", Home, a
    // browser's paste of "!".
    let mut input = TextInput::default();
    let mut keys = ClipboardKeys::default();
    input.typed.push_str("ab");
    input.keys.push(EditKey::plain(Edit::SelectAll));
    keys.press(ClipboardKey::Cut, &input);
    input.typed.push('c');
    keys.press(ClipboardKey::Paste, &input);
    input.typed.push('d');
    input.keys.push(EditKey::plain(Edit::Home));
    keys.press(ClipboardKey::Pasted("!".to_owned()), &input);
    let mut field = UiTextField::default();
    let mut board = Board::default();
    let mut clipboard = ClipboardInput::new(&keys, &mut board);
    field.take_with_clipboard(&input, &mut clipboard, Privacy::Open, &|_| None);
    assert_eq!(board.text.as_deref(), Some("ab"));
    assert_eq!(field.text, "!cabd");
}

/// A clipboard may take its time to answer: one frame asks it once, and not
/// at all for what it has just copied.
#[test]
fn a_frame_s_pastes_read_the_clipboard_once() {
    let mut keys = ClipboardKeys::default();
    let mut input = TextInput::default();
    for _ in 0..3 {
        keys.press(ClipboardKey::Paste, &input);
    }
    for mut board in [Board::holding("ab"), Board::default()] {
        let mut field = UiTextField::default();
        let mut clipboard = ClipboardInput::new(&keys, &mut board);
        field.take_with_clipboard(&input, &mut clipboard, Privacy::Open, &|_| None);
        assert_eq!(board.reads, 1, "held or empty");
        assert_eq!(field.text, board.text.unwrap_or_default().repeat(3));
    }
    // A copy between two pastes is what the second types.
    let mut keys = ClipboardKeys::default();
    keys.press(ClipboardKey::Paste, &input);
    input.keys.push(EditKey::plain(Edit::SelectAll));
    keys.press(ClipboardKey::Cut, &input);
    keys.press(ClipboardKey::Paste, &input);
    keys.press(ClipboardKey::Paste, &input);
    let mut field = UiTextField::with_text("x");
    let mut board = Board::holding("y");
    let mut clipboard = ClipboardInput::new(&keys, &mut board);
    field.take_with_clipboard(&input, &mut clipboard, Privacy::Open, &|_| None);
    assert_eq!((field.text.as_str(), board.reads), ("xyxy", 1));
}

#[test]
fn a_key_s_debug_never_shows_what_was_pasted() {
    let mut keys = ClipboardKeys::default();
    keys.press(
        ClipboardKey::Pasted("hunter2".to_owned()),
        &TextInput::default(),
    );
    let shown = format!("{keys:?}");
    assert!(shown.contains("Pasted(7 bytes)"), "{shown}");
    assert!(!shown.contains("hunter2"));
}

#[test]
fn keys_pressed_against_another_frame_s_typing_do_not_panic() {
    let mut keys = ClipboardKeys::default();
    let typed = TextInput {
        typed: "longer".to_owned(),
        ..TextInput::default()
    };
    keys.press(ClipboardKey::Paste, &typed);
    let mut field = UiTextField::default();
    let mut board = Board::holding("p");
    let mut clipboard = ClipboardInput::new(&keys, &mut board);
    field.take_with_clipboard(
        &TextInput::default(),
        &mut clipboard,
        Privacy::Open,
        &|_| None,
    );
    assert_eq!(field.text, "p");
}

#[test]
fn the_controls_give_the_keys_to_the_focused_field_alone() {
    let mut world = World::new();
    let field = world.spawn();
    world.insert(
        field,
        UiRect::pinned(Vec2::ZERO, Vec2::ZERO, Vec2::new(200.0, 30.0)),
    );
    world.insert(field, UiTextField::default());
    let mut keys = ClipboardKeys::default();
    keys.press(ClipboardKey::Paste, &TextInput::default());
    let mut board = Board::holding("invite");
    let mut controls = UiControls::default();
    let mut frame = |controls: &mut UiControls, board: &mut Board| {
        let layout = UiLayout::from_world(&world, Vec2::new(800.0, 600.0));
        let clipboard = ClipboardInput::new(&keys, board);
        let input = UiInput::default();
        controls.update_with_clipboard(&mut world, &layout, &[], None, &input, clipboard);
        let field = world.get::<UiTextField>(field).expect("a field");
        field.text.clone()
    };
    assert_eq!(frame(&mut controls, &mut board), "");
    assert_eq!(board.reads, 0, "no field: the clipboard is not read");
    controls.focus(Some(field));
    assert_eq!(frame(&mut controls, &mut board), "invite");
    assert!(controls.changed(field) && !controls.submitted(field));
}

/// The mark is the field's own: another one's copy is an ordinary one.
#[test]
fn a_field_marked_secret_copies_and_cuts_a_secret() {
    let mut world = World::new();
    let field = world.spawn();
    let size = Vec2::new(200.0, 30.0);
    world.insert(field, UiRect::pinned(Vec2::ZERO, Vec2::ZERO, size));
    let mut controls = UiControls::default();
    controls.focus(Some(field));
    for key in [ClipboardKey::Copy, ClipboardKey::Cut] {
        for marked in [false, true] {
            world.insert(field, selecting("my key", 0, 6));
            world.remove::<crate::UiSecretCopy>(field);
            if marked {
                world.insert(field, crate::UiSecretCopy);
            }
            let mut keys = ClipboardKeys::default();
            keys.press(key.clone(), &TextInput::default());
            let mut board = Board::default();
            let layout = UiLayout::from_world(&world, Vec2::new(800.0, 600.0));
            let clipboard = ClipboardInput::new(&keys, &mut board);
            let input = UiInput::default();
            controls.update_with_clipboard(&mut world, &layout, &[], None, &input, clipboard);
            assert_eq!(board.text.as_deref(), Some("my key"));
            assert_eq!(board.secret, marked, "{key:?}");
        }
    }
}

/// An implementor from before there were secrets copies them as any text.
#[test]
fn a_clipboard_that_knows_no_secrets_takes_the_text() {
    struct Plain(String);
    impl UiClipboard for Plain {
        fn text(&mut self) -> Option<String> {
            None
        }
        fn set_text(&mut self, text: &str) -> bool {
            text.clone_into(&mut self.0);
            true
        }
    }
    let mut plain = Plain(String::new());
    assert!(plain.set_secret_text("key"));
    assert_eq!(plain.0, "key");
}
