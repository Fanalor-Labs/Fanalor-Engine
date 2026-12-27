//! A measured text against the same text drawn: the HUD's mesh, in a rect
//! of the measured size.

use std::path::PathBuf;

use fanalor_assets::{AssetPath, Handle, DEFAULT_FONT};
use fanalor_ecs::World;
use fanalor_testkit::{
    copy_workspace_asset, scratch_root, NOTO_ARABIC, NOTO_DEVANAGARI, NOTO_HEBREW,
};

use super::*;
use crate::sprite::sheets::Sheets;
use crate::text::{icons, prepare, resolve_fonts, Align};
use crate::ui::{mesh, Rect, UiControls, UiLayout};
use crate::{SceneId, UiRect};

const SCREEN: Vec2 = Vec2::new(1000.0, 900.0);
/// Where the texts are drawn: no whole number, so what a rect's corners
/// lose in floats is there.
const AT: Vec2 = Vec2::new(613.37, 97.13);
/// The physical pixels a point is on a phone, on desktops at 100 %, 125 %
/// and 150 %, and under a HUD size that divides evenly into none.
const SCALES: [f32; 7] = [0.5, 0.7222, 1.0, 1.25, 1.333, 1.5, 3.17];

/// The stores a game's tick measures with, over a scratch asset root.
struct Stores {
    root: PathBuf,
    fonts: Fonts,
    atlases: Atlases,
    icons: IconShapes,
    locale: Locale,
}

impl Stores {
    fn new() -> Self {
        let root = scratch_root().keep();
        for file in [DEFAULT_FONT, NOTO_ARABIC, NOTO_DEVANAGARI, NOTO_HEBREW] {
            copy_workspace_asset(&root, file);
        }
        std::fs::create_dir_all(root.join("locale")).expect("a folder");
        let table = format!(
            r#"(version: 2, fonts: ["{NOTO_ARABIC}", "{NOTO_DEVANAGARI}", "{NOTO_HEBREW}"],
            strings: {{"chat.joined": "has joined the company, at long last"}})"#
        );
        std::fs::write(root.join("locale/en.ron"), table).expect("writes");
        Self {
            fonts: Fonts::new(&root),
            atlases: Atlases::new(&root),
            icons: IconShapes::default(),
            locale: Locale::open(&root, "en"),
            root,
        }
    }

    fn measure(&mut self, text: &Text, scale: f32, width: Option<f32>) -> TextSize {
        TextMeasure::new(
            &mut self.fonts,
            Some(&mut self.atlases),
            None,
            &mut self.icons,
        )
        .measure(text, &self.locale, scale, width)
    }

    /// The box of every glyph and icon drawn for `text` in a rect of
    /// `size` at [`AT`], in points from the rect's top at its aligned edge,
    /// a frame after it was spawned.
    fn drawn(&mut self, text: &Text, scale: f32, size: Vec2) -> Vec<(Vec2, Vec2)> {
        let mut world = World::new();
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        world.insert(entity, UiRect::pinned(Vec2::ZERO, AT, size));
        world.insert(entity, text.clone());
        self.locale.localize(&mut world);
        self.locale.apply_fonts(&mut self.fonts);
        resolve_fonts(&mut world, &mut self.fonts);
        prepare(&world, &mut self.fonts, scale);
        self.fonts.forge_texture(Handle::forge(7, 0));
        let sheets = Sheets {
            fonts: Some(&self.fonts),
            ..Sheets::default()
        };
        let layout = UiLayout::from_world(&world, SCREEN);
        let batch = mesh::batch(&world, sheets, &layout, scale, &UiControls::default());
        let from = AT + Vec2::new(size.x * text.align.share(), 0.0);
        batch
            .quad_vertices()
            .chunks(4)
            .map(|quad| {
                let at = |v: &fanalor_render::Vertex2D| Vec2::from(v.position) / scale - from;
                let first = at(&quad[0]);
                quad.iter()
                    .map(at)
                    .fold((first, first), |(min, max), p| (min.min(p), max.max(p)))
            })
            .collect()
    }
}

/// A 14-point text wrapping to its rect.
fn chat(content: &str) -> Text {
    Text {
        size: 14.0,
        max_width: Some(f32::INFINITY),
        ..Text::new(content)
    }
}

const PROSE: &str = "the newest at the foot, each broken into the rows it takes";

/// Every kind of text a chat may be handed, and the lines it takes at 160
/// points where they do not depend on the face's advances.
fn texts() -> Vec<(&'static str, Text, Option<usize>)> {
    vec![
        ("one line", chat("hello"), Some(1)),
        ("wrapped", chat(PROSE), None),
        ("lines of its own", chat("one\ntwo\n\nfour"), Some(4)),
        ("empty", chat(""), Some(1)),
        ("a newline at the end", chat("said\n"), Some(2)),
        ("only newlines", chat("\n\n"), Some(3)),
        ("spaces at the end", chat("said   "), Some(1)),
        (
            "a word wider than the rect",
            chat("Donaudampfschifffahrtsgesellschaftskapitän"),
            None,
        ),
        (
            "Arabic",
            chat("مرحبا بكم في هذه المدينة القديمة والجميلة"),
            None,
        ),
        (
            "Hebrew and Latin",
            chat("שלום לכולם from the company"),
            None,
        ),
        ("Devanagari", chat("नमस्ते दुनिया, आप सब कैसे हैं आज"), None),
        ("a letter no font has", chat("漢字 漢字"), Some(1)),
        (
            "centred",
            Text {
                align: Align::Center,
                ..chat(PROSE)
            },
            None,
        ),
        (
            "right, spaced",
            Text {
                align: Align::Right,
                line_spacing: 1.4,
                ..chat(PROSE)
            },
            None,
        ),
        (
            "rich",
            chat("[b]Rafa[/b]: [size=21]loud[/size] and [color=red]red[/color] words that wrap"),
            None,
        ),
        (
            "not wrapped",
            Text {
                max_width: None,
                ..chat(PROSE)
            },
            Some(1),
        ),
        (
            "wrapped short of its rect",
            Text {
                max_width: Some(90.0),
                ..chat(PROSE)
            },
            None,
        ),
        (
            "a key",
            Text {
                key: Some("chat.joined".to_owned()),
                ..chat("what the last language said, which is much longer than that")
            },
            None,
        ),
    ]
}

#[test]
fn a_rect_of_the_measured_size_draws_the_same_glyphs_inside_it() {
    let mut stores = Stores::new();
    for scale in SCALES {
        for (name, text, lines) in texts() {
            let name = format!("{name} at {scale}");
            let measured = stores.measure(&text, scale, Some(160.0));
            if let Some(lines) = lines {
                assert_eq!(measured.lines, lines, "{name}");
            }
            let wide = stores.drawn(&text, scale, Vec2::new(160.0, 400.0));
            let fitted = stores.drawn(&text, scale, measured.size);
            assert_eq!(wide.len(), fitted.len(), "{name}: other glyphs");
            // Placed on a whole pixel each time, so up to one apart.
            let near = 1.0 / scale + 1e-3;
            for (a, b) in wide.iter().zip(&fitted) {
                assert!(
                    a.0.distance(b.0) <= near * 1.5 && a.1.distance(b.1) <= near * 1.5,
                    "{name}: broken elsewhere, {a:?} and {b:?}"
                );
            }
            // Inside the box but for the ink a glyph has past its advance.
            let ink = 2.0 + near;
            let left = -measured.size.x * text.align.share();
            for (min, max) in &fitted {
                assert!(
                    min.x >= left - ink && max.x <= left + measured.size.x + ink,
                    "{name}: {min} to {max} is outside {measured:?}"
                );
                assert!(
                    min.y >= -ink && max.y <= measured.size.y + ink,
                    "{name}: {min} to {max} is outside {measured:?}"
                );
            }
        }
    }
}

/// The box is no larger than what is drawn needs: its widest line reaches
/// its edge, and each line adds a line's height.
#[test]
fn the_box_is_tight() {
    let mut stores = Stores::new();
    for scale in SCALES {
        let text = chat(PROSE);
        let measured = stores.measure(&text, scale, Some(160.0));
        assert!(measured.lines >= 3 && measured.size.x <= 160.1);
        let ink = stores.drawn(&text, scale, measured.size);
        let right = ink.iter().map(|(_, max)| max.x).fold(0.0, f32::max);
        assert!((right - measured.size.x).abs() < 2.0 + 1.0 / scale);

        let one = stores.measure(&chat("x"), scale, None).size.y;
        let two = stores.measure(&chat("x\nx"), scale, None).size.y;
        let all = one + (measured.lines - 1) as f32 * (two - one);
        assert!((measured.size.y - all).abs() < 0.01);
        assert!(one > 14.0 && one < 20.0, "a line of 14 points: {one}");
        assert_eq!(stores.measure(&chat(""), scale, None).size.y, one);
    }
}

/// A plain text's size is the same number of points at every scale, so one
/// kept from before the window was resized still fits.
#[test]
fn a_plain_texts_size_does_not_depend_on_the_scale() {
    let mut stores = Stores::new();
    for (name, text, _) in texts().into_iter().filter(|(name, ..)| *name != "rich") {
        let at_one = stores.measure(&text, 1.0, Some(160.0));
        for scale in SCALES {
            let measured = stores.measure(&text, scale, Some(160.0));
            assert_eq!(measured.lines, at_one.lines, "{name} at {scale}");
            assert!(
                measured.size.distance(at_one.size) < 0.01,
                "{name} at {scale}: {measured:?} for {at_one:?}"
            );
            let kept = stores.measure(&text, scale, Some(at_one.size.x));
            assert_eq!(kept.lines, at_one.lines, "{name}: broken at {scale}");
        }
    }
}

/// `count` texts of a few words, each with a size out of `sizes` and a
/// width of three to twenty ems to wrap at: the same ones every run.
fn many(count: usize, sizes: std::ops::Range<f32>) -> impl Iterator<Item = (Text, f32)> {
    let words: Vec<&str> = PROSE.split(' ').collect();
    let mut state = 0x268_u64;
    let mut next = move || {
        // Knuth's MMIX generator; its high bits are the good ones.
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 40) as f32 / (1u64 << 24) as f32
    };
    (0..count).map(move |_| {
        let content: Vec<&str> = (0..4 + (next() * 12.0) as usize)
            .map(|_| words[(next() * words.len() as f32) as usize])
            .collect();
        let size = sizes.start + next() * (sizes.end - sizes.start);
        let text = Text {
            size,
            ..chat(&content.join(" "))
        };
        (text, size * (3.0 + next() * 17.0))
    })
}

/// A plain text in the world, sized in units rather than points, is
/// measured as it is drawn there: at its own `pixels_per_em`.
#[test]
fn a_wrapped_text_in_the_world_is_measured_as_it_is_drawn() {
    let mut stores = Stores::new();
    for (mut text, width) in many(2000, 0.1..3.0) {
        text.max_width = Some(width);
        text.set_font(None, &mut stores.fonts);
        let measured = stores.measure(&text, 1.0, None);
        let drawn = shape::bounds(&text, &stores.fonts).expect("a face");
        assert!(
            measured.size.distance(drawn.max - drawn.min) < 0.01 * text.size,
            "{:?} at {width}: {measured:?} for {drawn:?}",
            text.size
        );
    }
}

/// Lines that end near the edge break at the same word at every scale, and
/// in a rect of the measured size.
#[test]
fn a_plain_text_breaks_the_same_at_every_scale() {
    let mut stores = Stores::new();
    for (text, width) in many(1000, 8.0..40.0) {
        let one = stores.measure(&text, 1.0, Some(width));
        assert!(one.size.x <= width + text.size / 1000.0, "{one:?}, {width}");
        for scale in SCALES {
            let measured = stores.measure(&text, scale, Some(width));
            assert_eq!(measured.lines, one.lines, "{scale}: {width}, {text:?}");
            let rect = Rect::new(AT, AT + one.size);
            let fitted = stores.measure(&text, scale, Some(rect.size().x));
            assert_eq!(fitted.lines, one.lines, "{scale}: {width}, {text:?}");
        }
    }
}

#[test]
fn a_font_that_will_not_load_is_measured_in_the_default_one() {
    let mut stores = Stores::new();
    let text = chat("a name");
    // No table has loaded it as a fallback.
    stores.locale = Locale::default();
    let default = stores.measure(&text, 1.0, None);
    let broken = Text {
        font: AssetPath::new("fonts/gone.ttf").ok(),
        ..text.clone()
    };
    assert_eq!(stores.measure(&broken, 1.0, None), default);
    assert_eq!(broken.font_handle, None, "the text is only read");

    // One a tag names, that nothing has loaded yet, is loaded.
    let named = Text {
        content: "[font=fonts/NotoSansArabic-Regular.ttf]اسم[/font]".to_owned(),
        ..text
    };
    let arabic = AssetPath::new(NOTO_ARABIC).expect("a path");
    assert_eq!(stores.fonts.by_path_handle(&arabic), None);
    assert!(stores.measure(&named, 1.0, None).size.y > default.size.y);
}

#[test]
fn no_font_at_all_is_no_size_and_no_line() {
    let root = scratch_root();
    let mut fonts = Fonts::new(&*root);
    let mut icons = IconShapes::default();
    let measured = TextMeasure::new(&mut fonts, None, None, &mut icons).measure(
        &chat("hello"),
        &Locale::default(),
        1.0,
        Some(100.0),
    );
    assert_eq!(measured, TextSize::default());
    assert_eq!((measured.size, measured.lines), (Vec2::ZERO, 0));
}

#[test]
fn a_size_or_a_width_that_is_no_number_does_not_panic() {
    let mut stores = Stores::new();
    for size in [0.0, -14.0, f32::NAN, f32::INFINITY] {
        let text = Text {
            size,
            ..chat("[b]a[/b] b")
        };
        let measured = stores.measure(&text, 1.0, Some(100.0));
        assert_eq!(measured.size, Vec2::ZERO, "{size}");
    }
    let unwrapped = stores.measure(&chat(PROSE), 1.0, None);
    for width in [0.0, -5.0, f32::NAN, f32::INFINITY] {
        let measured = stores.measure(&chat(PROSE), 1.0, Some(width));
        assert_eq!(measured, unwrapped, "{width}: wraps nothing, as drawn");
    }
}

/// An icon has its picture's shape before any device loaded it: a frame's
/// from its atlas, an image's from its header. One that is missing is
/// square, as the checker drawn for it is.
#[test]
fn an_icon_is_as_wide_as_its_picture() {
    let mut stores = Stores::new();
    image::RgbaImage::new(30, 10)
        .save(stores.root.join("wide.png"))
        .expect("writes");
    std::fs::write(
        stores.root.join("tall.atlas.ron"),
        "(version: 1, texture: Some(\"wide.png\"), grid: Some((cell: (5, 10), columns: 6, rows: 1)))",
    )
    .expect("writes");
    let mut width = |content: &str| stores.measure(&chat(content), 1.0, None).size.x;
    let square = width("[icon=gone.png]");
    assert!(square > 10.0);
    assert!((width("[icon=wide.png]") - 3.0 * square).abs() < 0.01);
    assert!((width("[icon=tall.atlas.ron/2]") - 0.5 * square).abs() < 0.01);

    // Read again only once it is said to have changed.
    image::RgbaImage::new(20, 10)
        .save(stores.root.join("wide.png"))
        .expect("writes");
    let path = AssetPath::new("wide.png").expect("a path");
    let width = |stores: &mut Stores| stores.measure(&chat("[icon=wide.png]"), 1.0, None).size.x;
    assert!((width(&mut stores) - 3.0 * square).abs() < 0.01);
    stores.icons.forget(&path);
    assert!((width(&mut stores) - 2.0 * square).abs() < 0.01);
}

/// Icons a text already holds are what it is drawn with.
#[test]
fn a_drawn_texts_own_icons_are_measured() {
    let mut stores = Stores::new();
    let icon = |aspect| icons::TextIcon {
        reference: "gone.png".to_owned(),
        texture: None,
        uvs: crate::sprite::quad::WHOLE_UVS,
        aspect,
    };
    let mut text = chat("[icon=gone.png]");
    let square = stores.measure(&text, 1.0, None).size.x;
    text.icons = vec![icon(2.0)];
    assert!((stores.measure(&text, 1.0, None).size.x - 2.0 * square).abs() < 0.01);
    // Its content changed since: they are another text's.
    text.content = "[icon=gone.png][icon=other.png]".to_owned();
    assert!((stores.measure(&text, 1.0, None).size.x - 2.0 * square).abs() < 0.01);
}

/// Measured at the width it is then drawn at, a text is laid out once: the
/// draw finds the measure's layout.
#[test]
fn a_measured_text_is_laid_out_once_for_the_draw() {
    let mut stores = Stores::new();
    let mut text = chat(PROSE);
    text.set_font(None, &mut stores.fonts);
    stores.measure(&text, 1.0, Some(160.0));
    let px = ui_px(&text, 1.0);
    let first = shape::layout_at(&text, &stores.fonts, px, Some(160.0)).expect("a face");
    stores.measure(&text, 1.0, Some(160.0));
    let again = shape::layout_at(&text, &stores.fonts, px, Some(160.0)).expect("a face");
    assert!(std::sync::Arc::ptr_eq(&first, &again));
}
