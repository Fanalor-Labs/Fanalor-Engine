//! A dropdown's label as drawn: in the middle of its button's height.

use fanalor_ecs::World;
use fanalor_render::glam::Vec2;

use super::{drawn, field, fonts};
use crate::ui::{UiDropdown, UiRect};
use crate::{SceneId, Text};

/// The top and bottom of what an entity saying `label` draws in a button
/// `height` tall at y 100, as a dropdown or as a plain text.
fn drawn_between(label: &str, height: f32, dropdown: bool) -> (f32, f32) {
    let (mut world, mut fonts) = (World::new(), fonts());
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(
        e,
        UiRect::pinned(Vec2::ZERO, Vec2::splat(100.0), Vec2::new(120.0, height)),
    );
    world.insert(
        e,
        Text {
            size: 20.0,
            ..Text::new(label)
        },
    );
    if dropdown {
        world.insert(
            e,
            UiDropdown {
                options: vec![label.to_owned()],
                ..UiDropdown::default()
            },
        );
    }
    let batch = drawn(&mut world, &mut fonts, None);
    batch.quad_vertices().iter().fold(
        (f32::INFINITY, f32::NEG_INFINITY),
        |(top, bottom), vertex| (top.min(vertex.position[1]), bottom.max(vertex.position[1])),
    )
}

/// The same label as a plain text: where its rect's top puts it.
fn plain(label: &str, height: f32) -> (f32, f32) {
    drawn_between(label, height, false)
}

#[test]
fn a_dropdowns_label_goes_down_by_half_of_what_its_button_has_to_spare() {
    // The bundled font's line is its ascent and its descent: each 20 points
    // more of a button put the label 10 lower, to a pixel.
    let (low, _) = drawn_between("Windowed", 40.0, true);
    let (lower, _) = drawn_between("Windowed", 60.0, true);
    assert!((lower - low - 10.0).abs() <= 1.0, "{low} then {lower}");
    // And as much room over its line as under it: 40 points, a line of 20
    // points' text is some 23 to 28 of them.
    let down = low - plain("Windowed", 40.0).0;
    assert!((5.0..=9.0).contains(&down), "{down} lower than at the top");
}

#[test]
fn a_label_of_2_lines_is_in_the_middle_as_a_whole() {
    let one = drawn_between("Window", 100.0, true);
    let two = drawn_between("Window\nWindow", 100.0, true);
    let middle = |(top, bottom): (f32, f32)| (top + bottom) / 2.0;
    assert!(two.0 < one.0 && two.1 > one.1, "{one:?} inside {two:?}");
    assert!(
        (middle(one) - middle(two)).abs() <= 1.0,
        "{one:?} and {two:?} share a middle"
    );
}

#[test]
fn a_label_taller_than_its_button_starts_at_its_top() {
    assert_eq!(
        drawn_between("Windowed", 10.0, true),
        plain("Windowed", 10.0)
    );
    // No height at all, as in a column with no room left.
    assert_eq!(drawn_between("Windowed", 0.0, true), plain("Windowed", 0.0));
}

#[test]
fn a_text_field_is_drawn_from_its_rects_top_as_it_was() {
    let (mut world, mut fonts) = (World::new(), fonts());
    field(&mut world, 200.0, "Hello");
    let batch = drawn(&mut world, &mut fonts, None);
    let top = batch
        .quad_vertices()
        .iter()
        .map(|v| v.position[1])
        .fold(f32::INFINITY, f32::min);
    assert_eq!(top, plain("Hello", 30.0).0);
}
