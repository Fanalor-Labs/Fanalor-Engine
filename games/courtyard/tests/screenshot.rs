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
//! `FANALOR_BLESS=1` writes the reference instead of comparing. A failure
//! prints the adapter and the log, and writes what was drawn beside the
//! reference, both as PNGs, into the test's folder under
//! `FANALOR_TEST_ARTIFACTS` (`support/witness.rs`), to look at.

use std::path::Path;

use fanalor_core::Screenshot;

#[path = "support/session.rs"]
mod session;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
/// The reference, under `tests/references/`.
const REFERENCE: &str = "first_frame";
/// The share of pixels that may differ from the reference.
const TOLERATED: f32 = 0.01;
/// How far apart two channels may be and still match.
const CHANNEL: u8 = 48;

#[test]
fn the_first_frame_matches_its_reference() {
    let mut witness = session::Witness::new("screenshot");
    let mut session = session::open(session::app(), WIDTH, HEIGHT);
    session.step(1, session::FRAME);
    let Some(shot) = session::screenshot(&mut session, &mut witness, "drawn", WIDTH, HEIGHT) else {
        return;
    };
    matches_reference(&mut witness, REFERENCE, &shot);
}

/// Compares `shot` with `tests/references/<name>.png`, or writes it there
/// under `FANALOR_BLESS=1`. The reference is kept by `witness` beside what
/// was drawn.
fn matches_reference(witness: &mut session::Witness, name: &str, shot: &Screenshot) {
    let (rgba, width, height) = (&shot.rgba, shot.width, shot.height);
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
    witness.keep(
        "reference",
        &Screenshot {
            width: reference.width(),
            height: reference.height(),
            rgba: reference.as_raw().clone(),
        },
    );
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
    assert!(
        share <= TOLERATED,
        "{name}: {differing} pixels ({:.2}%) differ from {}; drawn and reference: {}",
        share * 100.0,
        path.display(),
        witness.folder().display()
    );
}

fn save(path: &Path, rgba: &[u8], width: u32, height: u32) {
    use image::ImageEncoder;
    let file = std::fs::File::create(path).expect("the image file");
    image::codecs::png::PngEncoder::new(file)
        .write_image(rgba, width, height, image::ExtendedColorType::Rgba8)
        .expect("the image encodes");
}
