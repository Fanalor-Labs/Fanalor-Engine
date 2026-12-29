//! A hidden field as drawn: nothing on the screen may depend on its
//! letters, only on how many they are.

use super::*;
use crate::ui::{UiHiddenText, UiInput};

/// Texts of six characters that a plain field draws each its own way:
/// narrow, wide, with a space, right to left, both ways, brackets.
const SIX: [&str; 6] = ["iiiiii", "WWWWWW", "ab cde", "שלומות", "abשלום", "[b]x[/"];

/// Every vertex of `batch`: where, what it samples and its colour.
fn vertices(batch: &SpriteBatch) -> Vec<([f32; 2], [f32; 2], [f32; 4])> {
    batch
        .quad_vertices()
        .iter()
        .map(|v| (v.position, v.uv, v.color))
        .collect()
}

/// `text` in a field `width` wide, from `anchor` to `caret`, as drawn.
fn picture(text: &str, width: f32, (anchor, caret): (usize, usize)) -> SpriteBatch {
    let mut world = World::new();
    let name = field(&mut world, width, text);
    world.insert(name, UiHiddenText::default());
    let f = world.get_mut::<UiTextField>(name).expect("a field");
    (f.anchor, f.caret) = (anchor, caret);
    drawn(&mut world, &mut fonts(), Some(name))
}

#[test]
fn a_hidden_field_draws_the_same_whatever_its_letters_are() {
    // Wide enough, and so narrow that it scrolls.
    for width in [200.0, 25.0] {
        for span in [(6, 6), (0, 0), (1, 4), (5, 2)] {
            let first = picture(SIX[0], width, span);
            assert!(first.sprite_count() > 1);
            for text in &SIX[1..] {
                assert_eq!(
                    vertices(&picture(text, width, span)),
                    vertices(&first),
                    "{text} {width} {span:?}"
                );
            }
        }
    }
}

#[test]
fn a_hidden_field_draws_a_sign_a_letter_and_its_caret_after_them() {
    let batch = picture("Wi l", 200.0, (4, 4));
    assert_eq!(batch.sprite_count(), 5, "four signs and the caret");
    let caret = flat(&batch)[0];
    let two = flat(&picture("Wi l", 200.0, (2, 2)))[0];
    assert!((caret.0.x - 100.0 - 2.0 * (two.0.x - 100.0)).abs() <= 2.0);
}

#[test]
fn a_hidden_field_shows_its_placeholder_as_it_is() {
    let mut world = World::new();
    let mut fonts = fonts();
    let name = field(&mut world, 200.0, "");
    world.insert(name, UiHiddenText::default());
    world
        .get_mut::<UiTextField>(name)
        .expect("a field")
        .placeholder = "Password".to_owned();
    let batch = drawn(&mut world, &mut fonts, None);
    assert_eq!(world.get::<Text>(name).expect("a text").content, "Password");
    assert_eq!(batch.sprite_count(), 8);
}

#[test]
fn a_click_falls_on_the_same_letter_whatever_the_letters_are() {
    let caret = |text: &str, x: f32| {
        let mut world = World::new();
        let mut fonts = fonts();
        let name = field(&mut world, 200.0, text);
        world.insert(name, UiHiddenText::default());
        resolve_fonts(&mut world, &mut fonts);
        let layout = UiLayout::from_world(&world, SCREEN);
        let input = UiInput {
            pointer: Pointer {
                position: Some(Vec2::new(x, 110.0)),
                went_down: true,
                ..Pointer::default()
            },
            ..UiInput::default()
        };
        UiControls::default().update(&mut world, &layout, Some(&fonts), &input);
        world.get::<UiTextField>(name).expect("a field").caret
    };
    let places = |text: &str| -> Vec<usize> {
        (0..12)
            .map(|i| caret(text, 101.0 + 5.0 * i as f32))
            .collect()
    };
    let first = places(SIX[0]);
    assert!(first.is_sorted() && first[0] == 0 && first[11] == 6);
    for text in &SIX[1..] {
        assert_eq!(places(text), first, "{text}");
    }
}

/// The arrows step along the signs too: right is on, in Hebrew as well.
#[test]
fn an_arrow_steps_along_the_signs() {
    use crate::ui::text_field::{Edit, EditKey};
    for text in SIX {
        let mut world = World::new();
        let mut fonts = fonts();
        let name = field(&mut world, 200.0, text);
        world.insert(name, UiHiddenText::default());
        resolve_fonts(&mut world, &mut fonts);
        let layout = UiLayout::from_world(&world, SCREEN);
        let mut input = UiInput::default();
        input.text.keys = vec![EditKey::plain(Edit::Home), EditKey::plain(Edit::Right)];
        let mut controls = UiControls::default();
        controls.focus(Some(name));
        controls.update(&mut world, &layout, Some(&fonts), &input);
        let field = world.get::<UiTextField>(name).expect("a field");
        assert_eq!(field.caret, 1, "{text}");
    }
}
