//! The TV in the yard shows its 2D game: drawn headless from in front of
//! its screen, the screen is the court's green its `Camera2D` draws into
//! the render texture, and the picture moves as the ball and the paddles
//! play.
//!
//! Needs a GPU adapter, as `screenshot.rs` does: skips without one unless
//! `FANALOR_REQUIRE_GPU=1`. A failure prints the adapter and the log and
//! writes both shots (`support/witness.rs`).

use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{CameraFollow3D, Transform3D};

#[path = "support/session.rs"]
mod session;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
/// How far in front of the screen the camera stands, metres.
const BACK: f32 = 2.4;
/// The square in the middle of the picture sampled, pixels a side: well
/// inside the screen at that distance (about 230 × 130 pixels of court),
/// and clear of the HUD's minimap in the top-right corner.
const SAMPLED: u32 = 80;

/// The middle of the picture, as `(r, g, b)` per pixel.
fn middle(shot: &fanalor_core::Screenshot) -> Vec<[u8; 3]> {
    let (x0, y0) = ((WIDTH - SAMPLED) / 2, (HEIGHT - SAMPLED) / 2);
    let mut out = Vec::new();
    for y in y0..y0 + SAMPLED {
        for x in x0..x0 + SAMPLED {
            let [r, g, b, _] = shot.pixel(x, y).expect("inside the picture");
            out.push([r, g, b]);
        }
    }
    out
}

#[test]
fn the_tv_shows_its_2d_game_playing() {
    let mut witness = session::Witness::new("tv");
    let mut session = session::open(session::app(), WIDTH, HEIGHT);
    // The yard's camera, taken off the player and stood before the screen
    // (which faces the yard, −X), looking at its middle down −Z turned to
    // +X.
    let world = session.world_mut();
    let screen = session::named(world, "TV Screen");
    let at = world
        .get::<Transform3D>(screen)
        .expect("the screen is placed")
        .translation;
    let camera = session::named(world, "Camera");
    world.remove::<CameraFollow3D>(camera);
    world.insert(
        camera,
        Transform3D::from_translation(at - Vec3::X * BACK)
            .with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
    );
    session.step(1, session::FRAME);
    let Some(first) = session::screenshot(&mut session, &mut witness, "first", WIDTH, HEIGHT)
    else {
        return;
    };
    session.step(45, session::FRAME);
    let Some(later) = session::screenshot(&mut session, &mut witness, "later", WIDTH, HEIGHT)
    else {
        return;
    };

    let (first, later) = (middle(&first), middle(&later));
    let green = |pixels: &[[u8; 3]]| {
        pixels
            .iter()
            .filter(|[r, g, b]| *g > r.saturating_add(30) && *g > b.saturating_add(15))
            .count() as f32
            / pixels.len() as f32
    };
    let changed = first
        .iter()
        .zip(&later)
        .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 40))
        .count();
    eprintln!(
        "the screen's middle: {:.0}% court green, then {:.0}%; {changed} of {} pixels changed",
        green(&first) * 100.0,
        green(&later) * 100.0,
        first.len()
    );
    assert!(green(&first) > 0.6, "the court is on the screen");
    assert!(green(&later) > 0.6, "and stays there");
    assert!(changed > 0, "the game plays: the picture moved");
}
