//! Which scale a UI text is rasterized at: the screen's for the HUD's, its
//! panel's for a panel's — overlays (an open list) as their element.

use fanalor_assets::fonts::GlyphKey;
use fanalor_assets::{Fonts, DEFAULT_FONT};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_testkit::{copy_bundled_font, scratch_root};

use super::{prepare, prepare_panels, resolve_fonts};
use crate::ui::{UiDropdown, UiPanel3D, UiRect};
use crate::{hierarchy, SceneId, Text, Transform3D};

fn fonts() -> Fonts {
    let root = scratch_root().keep();
    copy_bundled_font(&root, DEFAULT_FONT);
    Fonts::new(root)
}

/// An open list saying `option` in a 20-point text, under `parent`.
fn open_list(world: &mut World, parent: Option<Entity>, option: &str) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, UiRect::default());
    world.insert(
        e,
        Text {
            size: 20.0,
            ..Text::new("")
        },
    );
    world.insert(
        e,
        UiDropdown {
            options: vec![option.to_owned()],
            open: true,
            ..UiDropdown::default()
        },
    );
    if let Some(parent) = parent {
        hierarchy::set_parent(world, e, parent).expect("parented");
    }
    e
}

fn has(fonts: &Fonts, c: char, px: u32) -> bool {
    let font = fonts.try_get(fonts.default_font()).expect("resolves");
    let face = font.face().expect("a face");
    fonts.atlas().contains(GlyphKey {
        font: fonts.default_font().index(),
        glyph: face.lookup_glyph_index(c),
        px,
        embolden: false,
    })
}

#[test]
fn an_open_list_on_a_panel_is_rasterized_at_the_panels_scale() {
    let mut fonts = fonts();
    let mut world = World::new();
    // 10.24 × 1 m at 400 a metre: 4096 × 400 points, drawn at half a
    // pixel a point.
    let panel = world.spawn();
    world.insert(panel, SceneId::new());
    world.insert(panel, Transform3D::from_translation(Vec3::ZERO));
    world.insert(panel, UiPanel3D::new(Vec2::new(10.24, 1.0)));
    let scale = world
        .get::<UiPanel3D>(panel)
        .and_then(UiPanel3D::picture)
        .expect("drawable")
        .scale;
    assert_eq!(scale, 0.5);
    open_list(&mut world, Some(panel), "Q");
    open_list(&mut world, None, "W");
    resolve_fonts(&mut world, &mut fonts);

    // The screen at 1.5 pixels a point: 30 pixels an em; the panel: 10.
    prepare(&world, &mut fonts, 1.5);
    assert!(has(&fonts, 'W', 30), "the HUD's list at the screen's");
    assert!(
        !has(&fonts, 'Q', 30),
        "the panel's list is not the screen's"
    );
    prepare_panels(&world, &mut fonts);
    assert!(has(&fonts, 'Q', 10), "the panel's list at its panel's");
    assert!(!has(&fonts, 'W', 10), "the HUD's list is not a panel's");
    assert_eq!(fonts.atlas().len(), 2, "each once, at its own size");
}
