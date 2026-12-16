//! The shipped world-space UI sample, `scenes/ui_panel3d.ron`, through the
//! engine's own frame, headless: its panel's red corner 100 × 50 pixels
//! at the panel's top-left, its green bar 380 × 40 at its bottom, its
//! title drawn — what the web test checks in the browser
//! (crates/fanalor-player/web/test/ui_panel3d.mjs). Skips without a GPU
//! adapter, unless `FANALOR_REQUIRE_GPU` is set.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the picture.

use std::path::PathBuf;

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, Screenshot, ScreenshotError};

/// Set to `1`, a machine with no GPU adapter fails instead of skipping.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";
const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;

/// The box of pixels `is` holds, `(x0, y0, x1, y1)`, and how many.
fn found(shot: &Screenshot, is: impl Fn([u8; 4]) -> bool) -> Option<((u32, u32, u32, u32), u32)> {
    let mut found: Option<((u32, u32, u32, u32), u32)> = None;
    for y in 0..shot.height {
        for x in 0..shot.width {
            if !is(shot.pixel(x, y).expect("on the picture")) {
                continue;
            }
            found = Some(match found {
                None => ((x, y, x + 1, y + 1), 1),
                Some(((x0, y0, x1, y1), n)) => {
                    ((x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1)), n + 1)
                }
            });
        }
    }
    found
}

fn within_one(got: (u32, u32, u32, u32), want: (u32, u32, u32, u32), what: &str) {
    let (g, w) = (
        [got.0, got.1, got.2, got.3],
        [want.0, want.1, want.2, want.3],
    );
    assert!(
        g.iter().zip(&w).all(|(g, w)| g.abs_diff(*w) <= 1),
        "{what}: {got:?}, wanted {want:?} ± 1"
    );
}

#[test]
fn the_shipped_panel_is_drawn_square_on() {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let app = App::default().with_asset_root(assets);
    let mut session = Headless::open(
        app,
        &AssetPath::new("scenes/ui_panel3d.ron").expect("valid"),
    )
    .expect("the world-space UI sample loads");
    session.step(1, 1.0 / 60.0);
    let shot = match session.screenshot(WIDTH, HEIGHT) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) => {
            assert!(
                std::env::var(REQUIRE_GPU).is_err(),
                "{REQUIRE_GPU} is set and there is no GPU adapter"
            );
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    if let Some(dir) = std::env::var_os("FANALOR_SHOT_DIR") {
        shot.save_png(&PathBuf::from(dir).join("ui-panel3d-scene.png"))
            .expect("the picture is written");
    }
    // The panel is the middle 400 × 200 pixels: x 280..680, y 170..370.
    let (red, n) = found(&shot, |p| p[0] > 200 && p[1] < 60 && p[2] < 60).expect("the corner");
    within_one(red, (280, 170, 380, 220), "the red corner");
    assert!(n.abs_diff(100 * 50) <= 150, "{n} red pixels");
    // The bar, 0.8 green over the dark backdrop: sRGB ~231.
    let (green, n) = found(&shot, |p| p[1] > 200 && p[0] < 120 && p[2] < 120).expect("the bar");
    within_one(green, (290, 320, 670, 360), "the green bar");
    assert!(n.abs_diff(380 * 40) <= 400, "{n} green pixels");
    // The title: white glyphs between the corner and the panel's edge.
    let (title, n) = found(&shot, |p| p[0] > 200 && p[1] > 200 && p[2] > 200).expect("the title");
    assert!(n > 300, "{n} title pixels");
    assert!(
        title.0 >= 400 && title.2 <= 670 && title.1 >= 180 && title.3 <= 220,
        "the title at {title:?}"
    );
    assert_eq!(session.ui_panel_draws(), 1);
}
