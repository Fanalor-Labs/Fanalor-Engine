//! What the courtyard's whole-game tests share: the first scene opened
//! headless with the game, and a frame drawn — or skipped, said on stderr,
//! on a machine with no GPU adapter, unless `FANALOR_REQUIRE_GPU=1` asks
//! for one, as CI's lavapipe step does. Each frame drawn is shown to the
//! test's [`Witness`], which reports it if the test fails.
//!
//! Each test file includes it with `#[path = "support/session.rs"]`; not
//! every one uses every part.
// Shared by several test binaries, each of which uses only part of it.
#![allow(dead_code)]

use std::path::Path;

use courtyard::{Courtyard, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, Screenshot, ScreenshotError, WindowConfig};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::Name;

#[path = "witness.rs"]
mod witness;

pub use witness::Witness;

/// Set to `1`, a machine with no GPU adapter fails a test that draws
/// instead of skipping it.
pub const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";

/// A tick at the player's rate.
pub const FRAME: f32 = 1.0 / 60.0;

/// The game as it ships, built as its binary builds it, before it opens.
pub fn app() -> App {
    App::new(WindowConfig::default())
        .with_asset_root(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
        .with_game(Courtyard::default())
}

/// `app`'s first scene, headless, laid out on a `width` × `height` screen.
pub fn open(app: App, width: u32, height: u32) -> Headless {
    let scene = AssetPath::new(FIRST_SCENE).expect("a valid path");
    Headless::open(app, &scene)
        .expect("the courtyard loads")
        .with_screen(Vec2::new(width as f32, height as f32))
}

/// The entity called `name`.
pub fn named(world: &World, name: &str) -> Entity {
    world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == name)
        .map(|(entity, _)| entity)
        .unwrap_or_else(|| panic!("the scene has no {name}"))
}

/// Whether [`REQUIRE_GPU`] is set to `1`.
pub fn gpu_required() -> bool {
    std::env::var(REQUIRE_GPU).is_ok_and(|value| value == "1")
}

/// `session` drawn at `width` × `height`, or `None` with no GPU adapter,
/// said — a failure instead under [`REQUIRE_GPU`]. Any other error fails.
/// The shot is kept by `witness` as `name`, with the adapter that drew it.
pub fn screenshot(
    session: &mut Headless,
    witness: &mut Witness,
    name: &str,
    width: u32,
    height: u32,
) -> Option<Screenshot> {
    let shot = session.screenshot(width, height);
    witness.saw(session);
    match shot {
        Ok(shot) => {
            witness.keep(name, &shot);
            Some(shot)
        }
        Err(ScreenshotError::NoDevice) => {
            assert!(
                !gpu_required(),
                "no GPU adapter, and {REQUIRE_GPU} asks for one"
            );
            eprintln!("no GPU adapter; skipping");
            None
        }
        Err(e) => panic!("{name}: {e}"),
    }
}
