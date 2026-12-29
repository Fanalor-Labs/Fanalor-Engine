use fanalor_assets::{Handle, DEFAULT_FONT};
use fanalor_testkit::{copy_workspace_asset, scratch_root, NOTO_DEVANAGARI, NOTO_HEBREW};

use super::*;
use crate::format::{from_scene_file, to_scene_file, ComponentRegistry};
use crate::ui::text_field::clipboard::{ClipboardInput, ClipboardKey, ClipboardKeys, UiClipboard};
use crate::ui::text_field::{Edit, EditKey, Preedit, TextInput};
use crate::ui::{UiControls, UiInput, UiLayout, UiRect, UiSecretCopy, UiTextField};
use crate::SceneId;

/// The faces of a project whose default font is the bundled `file`.
fn fonts(file: &str) -> Fonts {
    let root = scratch_root().keep();
    copy_workspace_asset(&root, file);
    if file != DEFAULT_FONT {
        std::fs::copy(root.join(file), root.join(DEFAULT_FONT)).expect("the face copies");
    }
    Fonts::new(root)
}

/// `mark`'s sign as a text in `fonts`' default face draws it.
fn drawn_as(mark: UiHiddenText, fonts: &Fonts) -> char {
    let style = Text {
        font_handle: Some(fonts.default_font()),
        ..Text::new("")
    };
    mark.drawable(Some(&style), Some(fonts))
}

#[test]
fn a_sign_no_font_has_is_drawn_as_one_they_have() {
    let ubuntu = fonts(DEFAULT_FONT);
    assert_eq!(drawn_as(UiHiddenText::default(), &ubuntu), '•');
    assert_eq!(drawn_as(UiHiddenText::with_sign('x'), &ubuntu), 'x');
    assert_eq!(drawn_as(UiHiddenText::with_sign('◆'), &ubuntu), '•');
    // This one has the asterisk but no bullet, and the next has neither.
    let devanagari = fonts(NOTO_DEVANAGARI);
    assert_eq!(drawn_as(UiHiddenText::default(), &devanagari), '*');
    let hebrew = fonts(NOTO_HEBREW);
    assert_eq!(drawn_as(UiHiddenText::default(), &hebrew), '-');
}

#[test]
fn a_sign_that_is_none_is_the_usual_one() {
    let fonts = fonts(DEFAULT_FONT);
    for sign in ['\n', '\0', '\u{2028}', '\u{ad}', '\u{200d}'] {
        let mark = UiHiddenText::with_sign(sign);
        assert_eq!(drawn_as(mark, &fonts), '•');
        assert_eq!(mark.drawable(None, None), '•', "nor with no fonts");
    }
    let nowhere = Text {
        font_handle: Some(Handle::forge(99, 0)),
        ..Text::new("")
    };
    let sign = UiHiddenText::default().drawable(Some(&nowhere), Some(&fonts));
    assert_eq!(sign, '•', "a font that is gone is the default's");
}

#[test]
fn a_mark_is_written_in_a_scene_with_the_sign_it_was_given() {
    let registry = ComponentRegistry::with_defaults();
    for (mark, written) in [
        (UiHiddenText::default(), "()"),
        (UiHiddenText::with_sign('*'), "(sign:'*')"),
    ] {
        let mut world = World::new();
        let field = world.spawn();
        world.insert(field, SceneId::new());
        world.insert(field, mark);
        let file = to_scene_file(&world, &registry).expect("it saves");
        let text = file.entities[0].components[UiHiddenText::NAME].get_ron();
        let text: String = text.split_whitespace().collect();
        assert_eq!(text.replace(",)", ")"), written);

        let mut loaded = World::new();
        from_scene_file(&file, &registry, &mut loaded).expect("it loads");
        let marks: Vec<UiHiddenText> = loaded.query::<UiHiddenText>().map(|(_, m)| *m).collect();
        assert_eq!(marks, [mark]);
    }
}

/// A clipboard in memory.
struct Board(Option<String>);

impl UiClipboard for Board {
    fn text(&mut self) -> Option<String> {
        self.0.clone()
    }

    fn set_text(&mut self, text: &str) -> bool {
        self.0 = Some(text.to_owned());
        true
    }
}

/// A hidden field holding `text`, all of it selected.
fn hidden(world: &mut World, text: &str) -> Entity {
    let entity = world.spawn();
    let size = fanalor_render::glam::Vec2::new(200.0, 30.0);
    let zero = fanalor_render::glam::Vec2::ZERO;
    world.insert(entity, UiRect::pinned(zero, zero, size));
    world.insert(entity, Text::new(""));
    let mut field = UiTextField::with_text(text);
    field.anchor = 0;
    world.insert(entity, field);
    world.insert(entity, UiHiddenText::default());
    entity
}

/// One frame of the controls with `entity` focused: `typed`, then `key`.
fn frame(
    world: &mut World,
    entity: Entity,
    typed: TextInput,
    key: Option<ClipboardKey>,
    board: &mut Board,
) {
    let mut keys = ClipboardKeys::default();
    if let Some(key) = key {
        keys.press(key, &typed);
    }
    let mut controls = UiControls::default();
    controls.focus(Some(entity));
    let layout = UiLayout::from_world(world, fanalor_render::glam::Vec2::new(800.0, 600.0));
    let input = UiInput {
        text: typed,
        ..UiInput::default()
    };
    let clipboard = ClipboardInput::new(&keys, board);
    controls.update_with_clipboard(world, &layout, &[], None, &input, clipboard);
}

fn text(world: &World, entity: Entity) -> &str {
    &world.get::<UiTextField>(entity).expect("a field").text
}

fn shown(world: &World, entity: Entity) -> &str {
    &world.get::<Text>(entity).expect("a text").content
}

#[test]
fn nothing_is_copied_or_cut_from_a_hidden_field() {
    let keys = [
        ClipboardKey::Copy,
        ClipboardKey::Cut,
        ClipboardKey::CutOrDelete,
    ];
    for key in keys {
        for secret in [false, true] {
            let mut world = World::new();
            let field = hidden(&mut world, "hunter2");
            if secret {
                world.insert(field, UiSecretCopy);
            }
            let mut board = Board(Some("before".to_owned()));
            let pressed = Some(key.clone());
            frame(&mut world, field, TextInput::default(), pressed, &mut board);
            assert_eq!(board.0.as_deref(), Some("before"), "{key:?}");
            assert_eq!(text(&world, field), "hunter2", "{key:?} deletes nothing");
        }
    }
}

#[test]
fn a_paste_goes_in_a_hidden_field_and_shows_as_signs() {
    let mut world = World::new();
    let field = hidden(&mut world, "old");
    let mut board = Board(Some("contraseña\n".to_owned()));
    let paste = Some(ClipboardKey::Paste);
    frame(&mut world, field, TextInput::default(), paste, &mut board);
    assert_eq!(text(&world, field), "contraseña");
    assert_eq!(shown(&world, field), "••••••••••", "one a letter");
}

#[test]
fn what_is_being_composed_is_hidden_too() {
    let mut world = World::new();
    let field = hidden(&mut world, "ab");
    let composing = TextInput {
        preedit: Some(Preedit {
            text: "にほ".to_owned(),
            cursor: None,
        }),
        ..TextInput::default()
    };
    frame(&mut world, field, composing, None, &mut Board(None));
    assert_eq!(shown(&world, field), "••••");
}

#[test]
fn a_word_at_a_time_does_not_tell_where_a_hidden_text_has_spaces() {
    let word = |edit, extend| EditKey {
        edit,
        extend,
        word: true,
    };
    let caret_after = |keys: &[EditKey]| {
        let mut world = World::new();
        let field = hidden(&mut world, "correct horse battery");
        let typed = TextInput {
            keys: keys.to_vec(),
            ..TextInput::default()
        };
        frame(&mut world, field, typed, None, &mut Board(None));
        let field = world.get::<UiTextField>(field).expect("a field");
        (field.caret, field.text.clone())
    };
    let end = EditKey::plain(Edit::End);
    let home = EditKey::plain(Edit::Home);
    let whole = "correct horse battery".to_owned();
    assert_eq!(
        caret_after(&[end, word(Edit::Left, false)]),
        (0, whole.clone())
    );
    assert_eq!(caret_after(&[home, word(Edit::Right, false)]), (21, whole));
    assert_eq!(
        caret_after(&[end, word(Edit::Backspace, false)]),
        (0, String::new())
    );
}

#[test]
fn the_text_shows_once_the_mark_is_off_and_is_copied_as_the_other_says() {
    let mut world = World::new();
    let field = hidden(&mut world, "hunter2");
    let mut board = Board(None);
    frame(&mut world, field, TextInput::default(), None, &mut board);
    assert_eq!(shown(&world, field), "•••••••");
    world.remove::<UiHiddenText>(field);
    let copy = Some(ClipboardKey::Copy);
    frame(&mut world, field, TextInput::default(), copy, &mut board);
    assert_eq!(shown(&world, field), "hunter2");
    assert_eq!(board.0.as_deref(), Some("hunter2"));
}
