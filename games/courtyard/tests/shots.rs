//! Screenshots of a scripted walk, for a person to look at: not a check.
//! `cargo test -p courtyard --test shots -- --ignored`, then open
//! `target/demo-shots/courtyard-*.png`.

use std::path::{Path, PathBuf};

use courtyard::{Courtyard, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, WindowConfig};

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

#[test]
#[ignore = "writes screenshots for a person to look at"]
fn capture() {
    let app = App::new(WindowConfig::default())
        .with_asset_root(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
        .with_game(Courtyard::default());
    let scene = AssetPath::new(FIRST_SCENE).expect("a path");
    let mut session = Headless::open(app, &scene)
        .expect("the scene loads")
        .with_screen(fanalor_render::glam::Vec2::new(1280.0, 720.0));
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
