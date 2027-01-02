//! Decals through the engine's own frame, headless: what shines and casts
//! on them, the materials that take them, the cameras that see them, their
//! pictures as their files come and change, and the device they outlive.
//! Each skips without a GPU adapter, unless `FANALOR_REQUIRE_GPU=1`.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

mod lamps;

use fanalor_assets::{AssetPath, BuiltinMesh};
use fanalor_core::{Headless, Screenshot};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_render::render3d::Tonemap;
use fanalor_render::wgpu;
use fanalor_scene::{
    Camera3D, CameraTarget, Decal3D, DecalMark3D, DirectionalLight3D, Environment3D,
    MeshInstance3D, PointLight3D, Projection3D, Shadows3D, Transform3D,
};
use fanalor_testkit::{png_bytes_with, scratch_root, Scratch};
use lamps::{cube, empty, furthest, pixel_of, place, shoot, SIZE};

const RED: [f32; 3] = [0.8, 0.05, 0.02];

/// From 8 m over `at`, 4 m to each side of it, −Z at the top: 25 pixels a
/// metre.
fn over(world: &mut World, at: Vec3) -> Entity {
    let eye = Transform3D::from_translation(at + Vec3::Y * 8.0).looking_at(at, Vec3::NEG_Z);
    let camera = place(world, eye);
    world.insert(
        camera,
        Camera3D {
            projection: Projection3D::Orthographic {
                size: 4.0,
                near: 0.1,
                far: 50.0,
            },
            tonemap: Tonemap::None,
            ..Camera3D::default()
        },
    );
    camera
}

/// A session under `root`'s assets with a floor 12 m across, its top at 0,
/// and the camera over it; nothing lights it.
fn floor(root: &Scratch, material: Option<&str>) -> Headless {
    let mut session = empty(root);
    let world = session.world_mut();
    let floor = cube(world, Vec3::NEG_Y * 0.1, Vec3::new(12.0, 0.2, 12.0));
    let mut mesh = MeshInstance3D::new(BuiltinMesh::Cube);
    mesh.material = material.map(path);
    world.insert(floor, mesh);
    over(world, Vec3::ZERO);
    let dark = Environment3D {
        ambient_energy: 0.0,
        ..Environment3D::default()
    };
    let all = place(world, Transform3D::default());
    world.insert(all, dark);
    session
}

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("valid")
}

fn lay(world: &mut World, at: Vec3, decal: Decal3D) -> Entity {
    let entity = place(world, Transform3D::from_translation(at));
    world.insert(entity, decal);
    entity
}

/// A disc of `color` shining by itself: its pixels are its colour.
fn glowing(radius: f32, color: [f32; 3]) -> Decal3D {
    Decal3D {
        color,
        emission: 1.0,
        ..Decal3D::disc(radius)
    }
}

fn at(shot: &Screenshot, world: &World, point: Vec3) -> [u8; 4] {
    let (x, y) = pixel_of(world, point);
    shot.pixel(x, y).expect("on the picture")
}

/// Whether `p` is `linear` once encoded, within a level.
fn is(p: [u8; 4], linear: [f32; 3]) -> bool {
    let wanted = linear.map(|c| {
        let s = if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round() as u8
    });
    (0..3).all(|i| p[i].abs_diff(wanted[i]) <= 1)
}

/// A white decal over a white floor is not there, whatever lights it: the
/// sun, its shadow, a lamp and the lamp's shadow are what they are on the
/// floor. A red one keeps the red of each.
#[test]
fn the_sun_the_lamps_and_their_shadows_fall_on_a_decal() {
    let root = scratch_root();
    let mut session = floor(&root, None);
    let world = session.world_mut();
    cube(world, Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.5, 1.0, 0.5));
    let from =
        Transform3D::from_translation(Vec3::ZERO).looking_at(Vec3::new(1.0, -1.0, 0.0), Vec3::Y);
    let sun = place(world, from);
    let light = DirectionalLight3D {
        energy: 0.5,
        shadows: Some(Shadows3D::default()),
        ..DirectionalLight3D::default()
    };
    world.insert(sun, light);
    let lamp = lamps::point(world, Vec3::new(0.0, 2.0, 2.0), 8.0);
    if let Some(light) = world.get_mut::<PointLight3D>(lamp) {
        light.energy = 3.0;
    }
    let Some(bare) = shoot(&mut session, "decals-bare") else {
        return;
    };
    let wide = |color| Decal3D {
        size: Vec3::new(10.0, 0.1, 10.0),
        color,
        ..Decal3D::default()
    };
    let decal = lay(session.world_mut(), Vec3::ZERO, wide([1.0; 3]));
    let white = shoot(&mut session, "decals-white").expect("a device");
    let (most, where_) = furthest(&bare, &white);
    assert!(most <= 1, "{most} at {where_:?}");
    session.world_mut().insert(decal, wide([1.0, 0.0, 0.0]));
    let red = shoot(&mut session, "decals-red").expect("a device");
    // In the sun's shadow, in the lamp's, in the light of both.
    let spots = [
        Vec3::new(0.7, 0.0, 0.0),
        Vec3::new(0.0, 0.0, -0.7),
        Vec3::new(-1.5, 0.0, 1.0),
    ];
    let level = spots.map(|spot| {
        let (a, b) = (
            at(&bare, session.world(), spot),
            at(&red, session.world(), spot),
        );
        assert!(a[0].abs_diff(b[0]) <= 1, "{spot}: {a:?} {b:?}");
        // What is left of the other channels is the gloss of any surface.
        assert!(b[1] < a[1] / 2, "{spot}: {a:?} {b:?}");
        b[0]
    });
    assert!(
        level[0] + 30 < level[2] && level[1] + 30 < level[2],
        "{level:?}"
    );
}

#[test]
fn emission_shows_in_the_dark_and_a_mesh_off_its_layers_has_none() {
    let root = scratch_root();
    let mut session = floor(&root, None);
    let world = session.world_mut();
    let block = cube(world, Vec3::new(1.0, 0.1, 0.0), Vec3::new(2.0, 0.2, 8.0));
    if let Some(mesh) = world.get_mut::<MeshInstance3D>(block) {
        mesh.light_layers = 0b10;
    }
    let mut decal = glowing(1.0, RED);
    decal.layers = 0b01;
    let decal = lay(world, Vec3::ZERO, decal);
    let Some(shot) = shoot(&mut session, "decals-layers") else {
        return;
    };
    let world = session.world();
    let (left, right) = (Vec3::new(-0.5, 0.0, 0.0), Vec3::new(0.5, 0.2, 0.0));
    assert!(is(at(&shot, world, left), RED));
    assert!(is(at(&shot, world, right), [0.0; 3]), "another layer's");
    let all = glowing(1.0, RED);
    session.world_mut().insert(decal, all);
    let shot = shoot(&mut session, "decals-all-layers").expect("a device");
    assert!(is(at(&shot, session.world(), right), RED));
}

/// A game's own surface has them over what it returned, lit or not, an
/// unlit one with what they give off added to their colour; a blended one
/// has none.
#[test]
fn a_custom_surface_takes_decals_and_a_blended_one_does_not() {
    let root = scratch_root();
    let source = "fn surface(in: SurfaceInput) -> Surface {
        var s = standard_surface(in);
        s.base_color = vec3<f32>(0.0, 0.4, 0.0);
        return s;
    }";
    std::fs::write(root.join("own.wgsl"), source).expect("written");
    let materials = [
        ("own", "shader: \"own.wgsl\", lighting: Unlit"),
        ("glass", "standard: (unlit: true, alpha: Blend)"),
        ("plain", "standard: (unlit: true)"),
    ];
    for (name, body) in materials {
        let text = format!("(version: 1, domain: Surface, {body})");
        std::fs::write(root.join(format!("{name}.material.ron")), text).expect("written");
    }
    let middle = |name: &str, emission: f32| {
        let mut session = floor(&root, Some(&format!("{name}.material.ron")));
        let mut decal = glowing(1.0, RED);
        decal.emission = emission;
        lay(session.world_mut(), Vec3::ZERO, decal);
        let shot = shoot(&mut session, &format!("decals-on-{name}"))?;
        let beside = at(&shot, session.world(), Vec3::X * 2.0);
        Some((at(&shot, session.world(), Vec3::ZERO), beside))
    };
    let Some((own, beside)) = middle("own", 0.0) else {
        return;
    };
    assert!(
        is(own, RED) && is(beside, [0.0, 0.4, 0.0]),
        "{own:?} {beside:?}"
    );
    let (plain, _) = middle("plain", 0.0).expect("a device");
    assert!(is(plain, RED), "{plain:?}");
    let brighter = RED.map(|c| c * 1.1);
    for name in ["own", "plain"] {
        let (glows, _) = middle(name, 0.1).expect("a device");
        assert!(is(glows, brighter), "{name}: {glows:?}");
    }
    let (glass, beside) = middle("glass", 1.0).expect("a device");
    assert_eq!(glass, beside, "what blends has none");
}

#[test]
fn two_cameras_each_lay_what_they_see() {
    let root = scratch_root();
    let mut session = floor(&root, None);
    let world = session.world_mut();
    let blue = [0.02, 0.1, 0.9];
    lay(world, Vec3::ZERO, glowing(1.0, RED));
    // 100 m away, with a floor of its own.
    let far = Vec3::X * 100.0;
    cube(world, far - Vec3::Y * 0.1, Vec3::new(12.0, 0.2, 12.0));
    lay(world, far, glowing(1.0, blue));
    let first = world.query::<Camera3D>().next().expect("the floor's").0;
    let second = over(world, far);
    for (camera, x) in [(first, 0.0), (second, 0.5)] {
        let camera = world.get_mut::<Camera3D>(camera).expect("a camera");
        camera.viewport.x = x;
        camera.viewport.width = 0.5;
    }
    let Some(shot) = shoot(&mut session, "decals-cameras") else {
        return;
    };
    let middle = |x| shot.pixel(x, SIZE / 2).expect("on the picture");
    assert!(is(middle(SIZE / 4), RED), "{:?}", middle(SIZE / 4));
    assert!(is(middle(SIZE * 3 / 4), blue), "{:?}", middle(SIZE * 3 / 4));
}

/// A picture whose file comes after the decal, then changes, through the
/// reload the file watch asks for; then the device lost under it.
#[test]
fn a_picture_shows_when_it_comes_as_it_changes_and_on_another_device() {
    let root = scratch_root();
    let save = |color: [u8; 4]| {
        let png = png_bytes_with(64, 64, |_, _| color);
        std::fs::write(root.join("mark.png"), png).expect("written");
    };
    let mut session = floor(&root, None);
    let decal = Decal3D {
        emission: 1.0,
        ..Decal3D::picture(path("mark.png"), Vec3::new(2.0, 1.0, 2.0))
    };
    lay(session.world_mut(), Vec3::ZERO, decal);
    let middle = |session: &mut Headless| {
        let shot = shoot(session, "decals-picture")?;
        Some(at(&shot, session.world(), Vec3::ZERO))
    };
    if middle(&mut session).is_none() {
        return;
    }
    for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
        save(color);
        session.reload(&path("mark.png"));
        assert_eq!(middle(&mut session), Some(color));
    }
    let gpu = session.gpu().expect("a screenshot made the device");
    gpu.device().destroy();
    let _ = gpu.poll(wgpu::PollType::Poll);
    assert!(gpu.is_lost());
    assert!(session.screenshot(SIZE, SIZE).is_err(), "it notices");
    assert_eq!(middle(&mut session), Some([0, 0, 255, 255]), "made again");
}

/// A decal showing a camera's picture is as live as a screen showing it,
/// and left out of that camera's own.
#[test]
fn a_camera_s_picture_on_the_floor_is_this_frame_s() {
    let root = scratch_root();
    std::fs::write(
        root.join("eye.rendertexture.ron"),
        "(version: 1, width: 64, height: 64)",
    )
    .expect("written");
    let mut session = floor(&root, None);
    let world = session.world_mut();
    let far = Vec3::X * 100.0;
    cube(world, far - Vec3::Y * 0.1, Vec3::new(12.0, 0.2, 12.0));
    let ground = lay(world, far, glowing(6.0, RED));
    let eye = over(world, far);
    world.insert(eye, CameraTarget::new(path("eye.rendertexture.ron")));
    let screen = Decal3D {
        emission: 1.0,
        ..Decal3D::picture(path("eye.rendertexture.ron"), Vec3::new(2.0, 1.0, 2.0))
    };
    lay(world, Vec3::ZERO, screen.clone());
    lay(world, far + Vec3::Y * 0.01, screen);
    let middle = |session: &mut Headless| {
        session.step(1, 1.0 / 60.0);
        let shot = shoot(session, "decals-live")?;
        Some(at(&shot, session.world(), Vec3::ZERO))
    };
    let Some(shown) = middle(&mut session) else {
        return;
    };
    assert!(is(shown, RED), "{shown:?}");
    let green = [0.1, 0.7, 0.1];
    session.world_mut().insert(ground, glowing(6.0, green));
    let shown = middle(&mut session).expect("a device");
    assert!(is(shown, green), "{shown:?}");
}

/// The box stays where it is: what moves under it slides, and a decal that
/// shrank to nothing or whose numbers broke is not drawn.
#[test]
fn what_moves_through_the_box_slides_under_the_decal() {
    let root = scratch_root();
    let mut session = floor(&root, None);
    let world = session.world_mut();
    let plate = cube(world, Vec3::new(-1.0, 0.1, 0.0), Vec3::new(3.0, 0.2, 3.0));
    let ring = Decal3D {
        mark: DecalMark3D::Ring { width: 0.3 },
        ..glowing(1.0, RED)
    };
    let ring = lay(world, Vec3::ZERO, ring);
    let Some(before) = shoot(&mut session, "decals-still") else {
        return;
    };
    let moved = Transform3D::from_translation(Vec3::new(0.7, 0.1, 0.4));
    let moved = moved.with_scale(Vec3::new(3.0, 0.2, 3.0));
    session.world_mut().insert(plate, moved);
    let after = shoot(&mut session, "decals-slid").expect("a device");
    let (most, where_) = furthest(&before, &after);
    assert!(most <= 1, "{most} at {where_:?}");
    session.world_mut().despawn(ring);
    let none = shoot(&mut session, "decals-none").expect("a device");
    for size in [Vec3::ZERO, Vec3::splat(f32::NAN), Vec3::splat(1.0e-30)] {
        let broken = Decal3D {
            size,
            ..glowing(1.0, RED)
        };
        let broken = lay(session.world_mut(), Vec3::ZERO, broken);
        let shot = shoot(&mut session, "decals-broken").expect("a device");
        assert!(shot.rgba == none.rgba, "{size}");
        session.world_mut().despawn(broken);
    }
}

/// The acceptance: seventeen on one floor draw sixteen — the farthest from
/// the middle of the view left off — and say so once.
#[test]
fn seventeen_on_a_mesh_draw_sixteen_and_say_so_once() {
    fanalor_core::logging::init_captured();
    let root = scratch_root();
    let mut session = floor(&root, None);
    let spots: Vec<Vec3> = (0..17)
        .map(|i| Vec3::new((i % 5) as f32 - 2.0, 0.0, (i / 5) as f32 - 1.0))
        .collect();
    for &spot in &spots {
        lay(session.world_mut(), spot, glowing(0.3, RED));
    }
    let mut said = 0;
    for _ in 0..3 {
        let Some(shot) = shoot(&mut session, "decals-seventeen") else {
            return;
        };
        let shown = |spot: &&Vec3| is(at(&shot, session.world(), **spot), RED);
        assert_eq!(spots.iter().filter(shown).count(), 16);
        let lines = session.take_logs();
        let lines = lines.iter().map(|line| line.message.as_str());
        said += lines
            .filter(|line| line.contains("more than 16 decals (up to 17)"))
            .count();
    }
    assert_eq!(said, 1, "once");
}
