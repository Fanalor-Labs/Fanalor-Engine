//! The courtyard's first frame, drawn headless and compared with a
//! reference image: the level, the sky, the shadows, Mira and her tag, the
//! minimap's render texture and the HUD all have to come out as they did.
//!
//! The reference is drawn by the software Vulkan driver (lavapipe); a
//! small share of differing pixels is allowed for a rasterizer that rounds
//! an edge the other way. With no GPU adapter the test says so and passes,
//! as the engine's other GPU tests do — unless `FANALOR_REQUIRE_GPU=1` is
//! set, when no adapter fails it. CI's workspace tests run before lavapipe
//! is installed, so there it skips; a step of its own after the install
//! runs it again with the variable set, where it must draw.
//!
//! `FANALOR_BLESS=1` writes the reference instead of comparing; a failed
//! comparison writes what was drawn into the system's temp dir, to look at.

use std::path::Path;

use courtyard::{Courtyard, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, ScreenshotError, WindowConfig};
use fanalor_render::glam::Vec2;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
/// The reference, under `tests/references/`.
const REFERENCE: &str = "first_frame";
/// The share of pixels that may differ from the reference.
const TOLERATED: f32 = 0.01;
/// How far apart two channels may be and still match.
const CHANNEL: u8 = 48;
/// Set to `1`, a machine with no GPU adapter fails the test instead of
/// skipping it: what CI's lavapipe step sets.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";

/// Whether [`REQUIRE_GPU`] is set to `1`.
fn gpu_required() -> bool {
    std::env::var(REQUIRE_GPU).is_ok_and(|value| value == "1")
}

#[test]
fn the_first_frame_matches_its_reference() {
    let app = App::new(WindowConfig::default())
        .with_asset_root(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
        .with_game(Courtyard);
    let scene = AssetPath::new(FIRST_SCENE).expect("a valid path");
    let mut session = Headless::open(app, &scene)
        .expect("the courtyard loads")
        .with_screen(Vec2::new(WIDTH as f32, HEIGHT as f32));
    session.step(1, 1.0 / 60.0);
    let shot = match session.screenshot(WIDTH, HEIGHT) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) => {
            assert!(
                !gpu_required(),
                "no GPU adapter, and {REQUIRE_GPU} asks for one"
            );
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    matches_reference(REFERENCE, &shot.rgba, WIDTH, HEIGHT);
}

/// Compares `rgba` with `tests/references/<name>.png`, or writes it there
/// under `FANALOR_BLESS=1`.
fn matches_reference(name: &str, rgba: &[u8], width: u32, height: u32) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/references")
        .join(format!("{name}.png"));
    if std::env::var_os("FANALOR_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        save(&path, rgba, width, height);
        return;
    }
    let reference = image::open(&path)
        .unwrap_or_else(|e| {
            panic!(
                "{}: {e}; run with FANALOR_BLESS=1 to write it",
                path.display()
            )
        })
        .to_rgba8();
    assert_eq!(
        (reference.width(), reference.height()),
        (width, height),
        "{name}: the reference is another size"
    );
    let differing = reference
        .as_raw()
        .chunks(4)
        .zip(rgba.chunks(4))
        .filter(|(a, b)| {
            a.iter()
                .zip(b.iter())
                .any(|(x, y)| x.abs_diff(*y) > CHANNEL)
        })
        .count();
    let share = differing as f32 / (width * height) as f32;
    eprintln!("{name}: {differing} pixels ({:.3}%) differ", share * 100.0);
    if share > TOLERATED {
        let actual = std::env::temp_dir().join(format!("courtyard-{name}.actual.png"));
        save(&actual, rgba, width, height);
        panic!(
            "{name}: {differing} pixels ({:.2}%) differ from {}; drawn: {}",
            share * 100.0,
            path.display(),
            actual.display()
        );
    }
}

fn save(path: &Path, rgba: &[u8], width: u32, height: u32) {
    use image::ImageEncoder;
    let file = std::fs::File::create(path).expect("the image file");
    image::codecs::png::PngEncoder::new(file)
        .write_image(rgba, width, height, image::ExtendedColorType::Rgba8)
        .expect("the image encodes");
}
