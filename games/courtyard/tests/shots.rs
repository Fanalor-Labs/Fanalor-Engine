//! Screenshots of a scripted walk, and of the torch at dusk and the marks
//! on the ground, for a person to look at: not a check.
//! `cargo test -p courtyard --test shots -- --ignored`, then open
//! `target/demo-shots/courtyard-*.png`.

use std::path::{Path, PathBuf};

use courtyard::{Courtyard, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, WindowConfig};
use fanalor_ecs::World;
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{Background3D, CameraFollow3D, DirectionalLight3D, Environment3D, Transform3D};

const FRAME: f32 = 1.0 / 60.0;

fn shot(session: &mut Headless, name: &str) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/demo-shots");
    std::fs::create_dir_all(&dir).expect("a folder for the shots");
    match session.screenshot(1280, 720) {
        Ok(image) => image
            .save_png(&dir.join(format!("courtyard-{name}.png")))
            .expect("the shot is written"),
        Err(e) => eprintln!("no shot: {e}"),
    }
}

/// The courtyard as it ships, laid out for the shots.
fn yard() -> Headless {
    let app = App::new(WindowConfig::default())
        .with_asset_root(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
        .with_game(Courtyard::default());
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    Headless::open(app, &scene)
        .expect("the scene loads")
        .with_screen(Vec2::new(1280.0, 720.0))
}

/// The component of its kind every one of `world` is changed by `change`.
fn each<T: 'static>(world: &mut World, change: impl Fn(&mut T)) {
    for (_, component) in world.query_mut::<T>() {
        change(component);
    }
}

/// Takes the yard's camera off the player, and looks from `eye` at `at`.
fn look(session: &mut Headless, eye: Vec3, at: Vec3) {
    let world = session.world_mut();
    let (camera, _) = world
        .query::<CameraFollow3D>()
        .next()
        .expect("the yard's camera");
    world.remove::<CameraFollow3D>(camera);
    let placed = Transform3D::from_translation(eye).looking_at(at, Vec3::Y);
    world.insert(camera, placed);
}

#[test]
#[ignore = "writes screenshots for a person to look at"]
fn capture() {
    let mut session = yard();
    session.step(2, FRAME);
    shot(&mut session, "1-start");
    session.press("move_forward");
    session.press("move_left");
    session.step(150, FRAME);
    session.release("move_left");
    session.step(60, FRAME);
    session.release("move_forward");
    shot(&mut session, "2-walked");
    for line in session.take_logs() {
        eprintln!("log: {line:?}");
    }
}

#[test]
#[ignore = "writes screenshots for a person to look at"]
fn the_torch_at_dusk() {
    let mut session = yard();
    session.step(2, FRAME);
    // The sun nearly down, and a dim blue sky.
    each(session.world_mut(), |sun: &mut DirectionalLight3D| {
        sun.energy = 0.05;
        sun.color = [0.6, 0.7, 1.0];
    });
    each(session.world_mut(), |sky: &mut Environment3D| {
        sky.ambient_energy = 0.15;
        sky.background = Background3D::Color([0.012, 0.018, 0.04]);
    });
    // The player a few steps before the torch, walking to it.
    let (player, _) = session
        .world()
        .query::<courtyard::Player>()
        .next()
        .expect("the player");
    session.world_mut().insert(
        player,
        Transform3D::from_translation(Vec3::new(9.3, 0.92, -0.6)),
    );
    session.press("move_forward");
    session.step(90, FRAME);
    look(
        &mut session,
        Vec3::new(5.4, 2.1, -0.2),
        Vec3::new(10.4, 1.0, -4.2),
    );
    session.step(2, FRAME);
    shot(&mut session, "3-dusk");
}

#[test]
#[ignore = "writes screenshots for a person to look at"]
fn prints_dust_and_ring() {
    let mut session = yard();
    session.step(2, FRAME);
    session.press("run");
    session.press("move_right");
    session.step(70, FRAME);
    session.release("move_right");
    session.press("move_forward");
    session.step(30, FRAME);
    // Out to its left, so neither its prints nor the ring is behind it.
    let (player, _) = session
        .world()
        .query::<courtyard::Player>()
        .next()
        .expect("the player");
    let at = session
        .world()
        .get::<Transform3D>(player)
        .expect("placed")
        .translation;
    look(
        &mut session,
        at + Vec3::new(-3.0, 1.6, 2.4),
        at + Vec3::new(0.0, -0.6, -1.8),
    );
    session.step(30, FRAME);
    // A few frames after a step: its dust is up.
    while session.clip_events().is_empty() {
        session.step(1, FRAME);
    }
    session.step(8, FRAME);
    shot(&mut session, "4-prints");
}
