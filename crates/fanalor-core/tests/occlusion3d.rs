//! Ambient occlusion through the engine's own frame, headless: the web
//! test's room as its project's file says, the file changed while it runs,
//! a lost device, and two cameras in one window. Skips without a GPU
//! adapter, unless `FANALOR_REQUIRE_GPU=1`.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

mod lamps;

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, Screenshot, ScreenshotError, DEFAULT_RENDER_SETTINGS};
use fanalor_ecs::World;
use fanalor_render::glam::Vec3;
use fanalor_render::wgpu;
use fanalor_scene::{Ambient3D, Camera3D, Environment3D};
use lamps::*;

/// The web test's picture.
const PAGE: (u32, u32) = (960, 540);

/// `world`'s ambient, and nothing else's light.
fn ambient(world: &mut World) {
    for (_, environment) in world.query_mut::<Environment3D>() {
        environment.ambient_energy = 1.0;
        environment.ambient = Ambient3D::Color([0.5; 3]);
    }
}

/// A floor, a wall and a box against both, under `root`'s settings.
fn room(root: &Path) -> Headless {
    let mut session = empty(root);
    let world = session.world_mut();
    wall(world, Vec3::NEG_Z, 2.0);
    wall(world, Vec3::NEG_Y, 1.0);
    cube(world, Vec3::new(0.0, -0.5, -1.5), Vec3::ONE);
    camera(
        world,
        (Vec3::new(0.5, 0.6, 1.5), Vec3::new(0.0, -0.6, -2.0)),
        60.0,
    );
    ambient(world);
    session
}

fn write(root: &Path, settings: &str) {
    std::fs::write(root.join(DEFAULT_RENDER_SETTINGS), settings).expect("written");
}

/// How many pixels `b` has darker than `a` by more than two levels, and
/// lighter.
fn darker(a: &Screenshot, b: &Screenshot) -> (usize, usize) {
    let (a, b) = (a.rgba.as_chunks::<4>().0, b.rgba.as_chunks::<4>().0);
    let by = |from: &[[u8; 4]], to: &[[u8; 4]]| {
        let pixels = from.iter().zip(to);
        pixels
            .filter(|(f, t)| f[1] > t[1].saturating_add(2))
            .count()
    };
    (by(a, b), by(b, a))
}

#[test]
fn the_web_s_room_is_drawn_as_the_browser_is_held_to() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../fanalor-player/web/test/fixtures/occlusion");
    let app = App::default().with_asset_root(root);
    let scene = AssetPath::new("scenes/occlusion.ron").expect("valid");
    let mut session = Headless::open(app, &scene).expect("the room loads");
    session.step(2, 1.0 / 60.0);
    let shot = match session.screenshot(PAGE.0, PAGE.1) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) if std::env::var_os("FANALOR_REQUIRE_GPU").is_none() => {
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    if let Some(dir) = std::env::var_os("FANALOR_SHOT_DIR") {
        shot.save_png(&Path::new(&dir).join("occlusion-web.png"))
            .expect("the picture is written");
    }
    // occlusion3d.mjs holds WebGPU and WebGL2 to the same.
    for (what, at, want) in [
        ("the open wall", (300, 100), [174, 174, 174]),
        ("the open floor", (480, 500), [174, 174, 174]),
        ("where they meet", (620, 358), [153, 153, 153]),
        ("the box's foot", (480, 408), [152, 152, 152]),
        ("the wall under the panel", (780, 151), [158, 158, 158]),
        ("the hard puff by the floor", (184, 430), [207, 177, 117]),
        ("the soft one's middle", (776, 384), [204, 176, 127]),
        ("the soft one by the floor", (776, 424), [182, 174, 167]),
        (
            "the lamp on the board's layers",
            (136, 100),
            [141, 187, 158],
        ),
        ("the stick's shadow there", (136, 68), [85, 139, 104]),
        ("its fourth texture", (178, 110), [153, 74, 42]),
        ("its fourth texture by the ledge", (178, 146), [137, 61, 31]),
        ("the board's decal", (80, 126), [84, 138, 104]),
        ("the decal by the ledge", (90, 145), [73, 126, 92]),
    ] {
        let got = shot.pixel(at.0, at.1).expect("on the picture");
        let apart = (0..3).map(|i| got[i].abs_diff(want[i])).max();
        assert!(apart <= Some(2), "{what}: {got:?}, not {want:?}");
    }
}

#[test]
fn the_project_s_file_turns_it_off_and_on_while_it_runs() {
    let root = fanalor_testkit::scratch_root();
    // No file: the default, which is on here.
    let mut session = room(root.path());
    let Some(default) = shoot(&mut session, "occlusion-default") else {
        return;
    };
    assert_eq!(session.occlusions_drawn(), 1);
    let file = AssetPath::new(DEFAULT_RENDER_SETTINGS).expect("valid");
    let mut with = |settings: &str| {
        write(root.path(), &format!("(version: 1{settings})"));
        session.reload(&file);
        let shot = shoot(&mut session, "occlusion-changed").expect("drawn");
        (shot, session.occlusions_drawn())
    };
    let (off, drawn) = with(", ambient_occlusion: (enabled: false)");
    assert_eq!(drawn, 1, "no pass");
    let (dark, light) = darker(&off, &default);
    assert!(dark > 1000 && light == 0, "{dark}, {light}");
    let (wide, drawn) = with(", ambient_occlusion: (radius: 1.0, intensity: 2.0)");
    assert_eq!(drawn, 2);
    let (dark, light) = darker(&default, &wide);
    assert!(dark > 1000 && light == 0, "{dark}, {light}");
    // A file that does not name it is what no file is.
    let (again, _) = with("");
    assert_eq!(furthest(&again, &default).0, 0);
    assert_eq!(
        furthest(&with(", ambient_occlusion: (enabled: false)").0, &off).0,
        0
    );
}

#[test]
fn a_lost_device_has_its_occlusion_again() {
    let root = fanalor_testkit::scratch_root();
    let mut session = room(root.path());
    let Some(healthy) = shoot(&mut session, "occlusion-healthy") else {
        return;
    };
    let gpu = session.gpu().expect("a screenshot made the device");
    gpu.device().destroy();
    let _ = gpu.poll(wgpu::PollType::Poll);
    assert_eq!(
        session.screenshot(SIZE, SIZE),
        Err(ScreenshotError::DeviceLost)
    );
    let again = shoot(&mut session, "occlusion-again").expect("drawn");
    assert_eq!(furthest(&healthy, &again).0, 0);
    assert_eq!(session.occlusions_drawn(), 1, "the new device's");
}

#[test]
fn two_cameras_in_a_window_are_each_as_it_is_alone() {
    let root = fanalor_testkit::scratch_root();
    let mut session = room(root.path());
    let world = session.world_mut();
    let second = camera(
        world,
        (Vec3::new(-2.0, 1.0, 2.0), Vec3::new(0.0, -0.8, -1.5)),
        40.0,
    );
    ambient(world);
    let first = world
        .query::<Camera3D>()
        .map(|(entity, _)| entity)
        .find(|entity| *entity != second)
        .expect("the room's");
    // Of two sizes, side by side; then each with the other switched off.
    let parts = [(first, 0.0, 0.36), (second, 0.36, 0.64)];
    let show = |session: &mut Headless, shown: &[fanalor_ecs::Entity]| {
        for (entity, camera) in session.world_mut().query_mut::<Camera3D>() {
            let (_, x, width) = parts.iter().find(|p| p.0 == entity).expect("one of two");
            (camera.viewport.x, camera.viewport.width) = (*x, *width);
            camera.active = shown.contains(&entity);
        }
        shoot(session, &format!("occlusion-two-{}", shown.len()))
    };
    let Some(both) = show(&mut session, &[first, second]) else {
        return;
    };
    assert_eq!(session.occlusions_drawn(), 2);
    for (entity, x, width) in parts {
        let alone = show(&mut session, &[entity]).expect("drawn");
        let columns = (x * SIZE as f32) as u32 + 1..((x + width) * SIZE as f32) as u32 - 1;
        for column in columns {
            for y in 0..SIZE {
                let (a, b) = (both.pixel(column, y), alone.pixel(column, y));
                assert_eq!(a, b, "{column}, {y}");
            }
        }
    }
}

#[test]
fn another_world_drawn_between_two_frames_darkens_nothing_of_this_one() {
    let root = fanalor_testkit::scratch_root();
    fanalor_testkit::copy_workspace_asset(&root, "scenes/lamps3d.ron");
    let mut session = room(root.path());
    let Some(alone) = shoot(&mut session, "occlusion-alone") else {
        return;
    };
    // A scene's thumbnail: a world, an eye and a size of its own.
    let sample = [AssetPath::new("scenes/lamps3d.ron").expect("valid")];
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while session.thumbnails(&sample).shown < 1 {
        assert!(std::time::Instant::now() < limit, "no thumbnail");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(session.occlusions_drawn() > 1, "it has its own");
    let after = shoot(&mut session, "occlusion-after").expect("drawn");
    assert_eq!(furthest(&alone, &after).0, 0);
}
