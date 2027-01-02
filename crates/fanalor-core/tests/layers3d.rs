//! Textures with layers through the engine's own frame, headless: the web
//! tests' fixture
//! `crates/fanalor-player/web/test/fixtures/assets/scenes/layers3d.ron` — a
//! strip for each of 1, 2, 5, 6, 7, 8 and 12 layers, a band a layer, and the
//! engine's ground of eight — drawn whole, and a copy of it whose files change
//! under a running session, whose device is lost and whose scene is loaded over
//! frames. Each skips without a GPU adapter.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.
//! `cargo test -p fanalor-core --test layers3d -- --ignored` writes the
//! fixture's pictures again.

use std::path::{Path, PathBuf};

use fanalor_assets::{AssetPath, BuiltinMesh};
use fanalor_core::{logging, App, Headless, Screenshot, ScreenshotError};
use fanalor_ecs::World;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_render::render3d::Tonemap;
use fanalor_render::wgpu;
use fanalor_scene::{Camera3D, DirectionalLight3D, MeshInstance3D, Transform3D};
use fanalor_testkit::{png_bytes, png_bytes_with, scratch_root, Scratch};

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;
const FRAME: f32 = 1.0 / 60.0;

/// Each strip's layers, from the top, and the ground's under them.
const STRIPS: [u32; 8] = [1, 2, 5, 6, 7, 8, 12, 8];

/// The fixture's layer `i`.
fn colour(i: u32) -> [u8; 3] {
    let i = i as u8;
    [20 * i + 10, 255 - 20 * i, (i % 3) * 120]
}

/// The pictures of `textures/layers/`, each by its name.
fn pictures() -> Vec<(String, Vec<u8>)> {
    let weights = |first: u32| {
        // Each layer whole in its own eighth across.
        png_bytes_with(64, 4, move |x, _| {
            std::array::from_fn(|channel| {
                if x / 8 == first + channel as u32 {
                    255
                } else {
                    0
                }
            })
        })
    };
    let layers = (0..12).map(|i| {
        let [r, g, b] = colour(i);
        (format!("{i}.png"), png_bytes(4, 4, [r, g, b, 255]))
    });
    layers
        .chain([
            ("weights_a.png".to_owned(), weights(0)),
            ("weights_b.png".to_owned(), weights(4)),
        ])
        .collect()
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../fanalor-player/web/test/fixtures/assets")
}

/// A copy of the fixture to change.
fn copied() -> Scratch {
    let root = scratch_root();
    let from = fixture();
    for folder in ["scenes", "materials", "textures/layers"] {
        std::fs::create_dir_all(root.join(folder)).expect("a folder");
        for file in std::fs::read_dir(from.join(folder)).expect("the fixture") {
            let file = file.expect("a file");
            if file.path().is_file() {
                let to = root.join(folder).join(file.file_name());
                std::fs::copy(file.path(), to).expect("copied");
            }
        }
    }
    root
}

fn open(root: &Path) -> Headless {
    let app = App::default().with_asset_root(root.to_path_buf());
    Headless::open(app, &path("scenes/layers3d.ron")).expect("the fixture loads")
}

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a path")
}

fn shoot(session: &mut Headless, name: &str) -> Option<Screenshot> {
    session.step(1, FRAME);
    let shot = match session.screenshot(WIDTH, HEIGHT) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) => {
            eprintln!("no GPU adapter; skipping");
            return None;
        }
        Err(e) => panic!("{e}"),
    };
    if let Some(dir) = std::env::var_os("FANALOR_SHOT_DIR") {
        let path = PathBuf::from(dir).join(format!("{name}.png"));
        shot.save_png(&path).expect("the picture is written");
    }
    Some(shot)
}

/// What a colour shows as: unlit, through the camera's AgX.
fn shown(rgb: [u8; 3]) -> [u8; 3] {
    let linear = rgb.map(|byte| {
        let s = f32::from(byte) / 255.0;
        if s <= 0.040_45 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    });
    Tonemap::AgX.apply(linear).map(|c| {
        let c = c.clamp(0.0, 1.0);
        let s = if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round() as u8
    })
}

/// The middle of band `band` of strip `strip`: 100 pixels a metre, 9 m wide.
fn middle(strip: usize, band: u32) -> (u32, u32) {
    let across = (band as f32 + 0.5) / STRIPS[strip] as f32;
    let down = if strip == 7 {
        2.0
    } else {
        -2.35 + 0.55 * strip as f32
    };
    let x = (WIDTH as f32 - 900.0) / 2.0 + across * 900.0;
    (x as u32, (HEIGHT as f32 / 2.0 + down * 100.0) as u32)
}

/// Every band of every strip but the fixture's `wrong` ones — a layer, and
/// what it is now — is its layer's colour.
fn assert_bands(shot: &Screenshot, now: &[(u32, [u8; 3])], when: &str) {
    for (strip, &layers) in STRIPS.iter().enumerate() {
        for band in 0..layers {
            let changed = now.iter().find(|(layer, _)| *layer == band);
            let want = shown(changed.map_or_else(|| colour(band), |(_, rgb)| *rgb));
            let (x, y) = middle(strip, band);
            let got = shot.pixel(x, y).expect("on the picture");
            let near = (0..3).all(|c| got[c].abs_diff(want[c]) <= 2);
            assert!(
                near,
                "{when}: layer {band} of strip {strip}, {layers} layers: {got:?}, not {want:?}"
            );
        }
    }
}

#[test]
fn the_fixture_s_pictures_are_what_the_code_makes() {
    for (name, bytes) in pictures() {
        let shipped = std::fs::read(fixture().join("textures/layers").join(&name));
        assert!(
            shipped.is_ok_and(|shipped| shipped == bytes),
            "{name}: run `cargo test -p fanalor-core --test layers3d -- --ignored`"
        );
    }
    // And its ground is the engine's.
    let engine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let ground = |root: &Path| std::fs::read(root.join("materials/ground.wgsl")).expect("there");
    assert_eq!(ground(&fixture()), ground(&engine));
}

#[test]
#[ignore = "writes the fixture's pictures"]
fn write_the_fixture_s_pictures() {
    let folder = fixture().join("textures/layers");
    std::fs::create_dir_all(&folder).expect("a folder");
    for (name, bytes) in pictures() {
        std::fs::write(folder.join(name), bytes).expect("written");
    }
}

#[test]
fn every_layer_is_drawn_whatever_their_count_and_the_ground_where_it_is_whole() {
    let mut session = open(&fixture());
    let Some(shot) = shoot(&mut session, "layers3d") else {
        return;
    };
    assert_bands(&shot, &[], "the first frame");
    // What `layers3d.mjs` looks for.
    let web: Vec<[u8; 3]> = (0..12).map(|i| shown(colour(i))).collect();
    println!("{web:?}");
}

#[test]
fn a_file_that_changes_is_drawn_in_its_layer_alone() {
    let root = copied();
    let mut session = open(&root);
    if shoot(&mut session, "layers3d-copied").is_none() {
        return;
    }
    let changed = path("textures/layers/3.png");
    let write = |bytes: &[u8]| std::fs::write(root.join(changed.as_str()), bytes).expect("written");
    let red = [250, 10, 10];
    write(&png_bytes(4, 4, [250, 10, 10, 255]));
    session.reload(&changed);
    let shot = shoot(&mut session, "layers3d-red").expect("a frame");
    assert_bands(&shot, &[(3, red)], "repainted");
    // Half a file, as an editor saving leaves for a moment: kept.
    write(b"\x89PNG");
    session.reload(&changed);
    let shot = shoot(&mut session, "layers3d-truncated").expect("a frame");
    assert_bands(&shot, &[(3, red)], "truncated");
    // Another size: resized to the others'.
    write(&png_bytes(16, 8, [10, 10, 250, 255]));
    session.reload(&changed);
    let shot = shoot(&mut session, "layers3d-larger").expect("a frame");
    assert_bands(&shot, &[(3, [10, 10, 250])], "larger");
    // The first, whose size they all take: every one made again.
    let first = path("textures/layers/0.png");
    let larger = png_bytes(8, 8, [90, 90, 90, 255]);
    std::fs::write(root.join(first.as_str()), larger).expect("written");
    session.reload(&first);
    let shot = shoot(&mut session, "layers3d-first-larger").expect("a frame");
    let now = [(0, [90; 3]), (3, [10, 10, 250])];
    assert_bands(&shot, &now, "the first larger");
}

#[test]
fn a_missing_layer_is_the_checker_in_its_place_alone_and_is_mended() {
    let root = copied();
    let gone = path("textures/layers/1.png");
    std::fs::remove_file(root.join(gone.as_str())).expect("removed");
    logging::init_captured();
    let mut session = open(&root);
    let Some(shot) = shoot(&mut session, "layers3d-missing") else {
        return;
    };
    // 2 layers, strip 1: its second band is the magenta and black checks.
    let (x, y) = middle(1, 1);
    let band: Vec<[u8; 4]> = (x - 200..x + 200)
        .flat_map(|x| (y - 20..y + 20).map(move |y| (x, y)))
        .map(|(x, y)| shot.pixel(x, y).expect("on the picture"))
        .collect();
    let near = |rgb: [u8; 3]| {
        let want = shown(rgb);
        let near = |p: &&[u8; 4]| (0..3).all(|c| p[c].abs_diff(want[c]) <= 3);
        band.iter().filter(near).count()
    };
    let (magenta, black) = (near([255, 0, 255]), near([0; 3]));
    assert!(
        magenta > 2_000 && black > 2_000,
        "{magenta} magenta, {black} black"
    );
    let logs = session.take_logs();
    let said = logs.iter().filter(|l| {
        l.level == log::Level::Warn && l.message.contains("layer 1 is the missing-texture checker")
    });
    // One for each list of files it is in: six strips and the ground, whose
    // list is the eight-layer strip's.
    assert_eq!(said.count(), 6, "{logs:#?}");
    // There again: drawn the next frame, and every other as it was.
    let [r, g, b] = colour(1);
    let bytes = png_bytes(4, 4, [r, g, b, 255]);
    std::fs::write(root.join(gone.as_str()), bytes).expect("written");
    session.reload(&gone);
    let shot = shoot(&mut session, "layers3d-mended").expect("a frame");
    assert_bands(&shot, &[], "mended");
}

#[test]
fn a_lost_device_s_layers_are_made_again() {
    let mut session = open(&fixture());
    let Some(healthy) = shoot(&mut session, "layers3d-healthy") else {
        return;
    };
    let gpu = session.gpu().expect("a screenshot made the device");
    gpu.device().destroy();
    let _ = gpu.poll(wgpu::PollType::Poll);
    assert_eq!(
        session.screenshot(WIDTH, HEIGHT),
        Err(ScreenshotError::DeviceLost)
    );
    let again = session.screenshot(WIDTH, HEIGHT).expect("the next draws");
    assert!(again.rgba == healthy.rgba, "the same frame");
}

/// The ground a new 3D game starts with, on a plane 24 m wide seen at a
/// slant: every one of its four layers somewhere, no file of it missing.
#[test]
fn the_ground_a_game_starts_with_draws_its_four_layers() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut app = App::default().with_asset_root(assets);
    let world = &mut app.world;
    let spawn = |world: &mut World, at: Transform3D| {
        let entity = world.spawn();
        world.insert(entity, at);
        entity
    };
    let eye = Transform3D {
        translation: Vec3::new(0.0, 9.0, 15.0),
        rotation: Quat::from_rotation_x(-0.62),
        scale: Vec3::ONE,
    };
    let camera = spawn(world, eye);
    world.insert(camera, Camera3D::default());
    let down = Transform3D {
        rotation: Quat::from_rotation_y(0.6) * Quat::from_rotation_x(-0.9),
        ..Transform3D::default()
    };
    let sun = spawn(world, down);
    world.insert(
        sun,
        DirectionalLight3D {
            energy: 2.5,
            ..DirectionalLight3D::default()
        },
    );
    let wide = Transform3D {
        scale: Vec3::new(24.0, 1.0, 24.0),
        ..Transform3D::default()
    };
    let ground = spawn(world, wide);
    world.insert(
        ground,
        MeshInstance3D {
            material: Some(path("materials/ground.material.ron")),
            ..MeshInstance3D::new(BuiltinMesh::Plane)
        },
    );
    let mut session = Headless::new(app);
    let Some(shot) = shoot(&mut session, "ground") else {
        return;
    };
    let view = fanalor_scene::camera3d::active_view(session.world(), 16.0 / 9.0).expect("a camera");
    // The mean of 15 x 15 pixels about where the weights picture is `(u, v)`.
    let mean = |u: f32, v: f32| {
        let on = Vec3::new((u - 0.5) * 24.0, 0.0, (v - 0.5) * 24.0);
        let clip = view.view_projection() * on.extend(1.0);
        let (x, y) = (clip.x / clip.w, clip.y / clip.w);
        let (x, y) = (
            ((x * 0.5 + 0.5) * WIDTH as f32) as u32,
            ((0.5 - y * 0.5) * HEIGHT as f32) as u32,
        );
        let mut sum = [0u32; 3];
        for (x, y) in (x - 7..=x + 7).flat_map(|x| (y - 7..=y + 7).map(move |y| (x, y))) {
            let p = shot.pixel(x, y).expect("on the picture");
            (0..3).for_each(|c| sum[c] += u32::from(p[c]));
        }
        sum.map(|c| (c / 225) as i32)
    };
    let (grass, earth) = (mean(0.25, 0.3), mean(0.585, 0.7));
    let (rock, sand) = (mean(0.85, 0.15), mean(0.15, 0.85));
    println!("grass {grass:?}, earth {earth:?}, rock {rock:?}, sand {sand:?}");
    assert!(
        grass[1] > grass[0] + 10 && grass[1] > grass[2] + 20,
        "{grass:?}"
    );
    assert!(
        earth[0] > earth[1] + 8 && earth[1] > earth[2] + 8,
        "{earth:?}"
    );
    assert!(
        rock.iter().all(|c| (c - rock[1]).abs() < 12) && rock[1] > earth[1],
        "{rock:?}"
    );
    assert!(sand[0] > rock[0] + 15 && sand[0] > sand[2] + 20, "{sand:?}");
}
