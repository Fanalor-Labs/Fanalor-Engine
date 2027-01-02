//! The torch on the east wall: its light flickers and never goes out, its
//! flame and its smoke burn and rise, and it casts shadows — drawn
//! headless, a crate before it darkens the ground behind, and not with its
//! shadows off.
//!
//! The drawing needs a GPU adapter, as `screenshot.rs` does.

use fanalor_core::{Headless, Screenshot};
use fanalor_ecs::World;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{
    Ambient3D, CameraFollow3D, DirectionalLight3D, Environment3D, ParticleEmitter3D, PointLight3D,
    Transform3D,
};

#[path = "support/session.rs"]
mod session;

use session::{named, FRAME};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;
const LIGHT: &str = "Torch Light";

fn light(world: &World) -> PointLight3D {
    *world
        .get::<PointLight3D>(named(world, LIGHT))
        .expect("the torch's light")
}

#[test]
fn the_torch_flickers_gently_and_its_flame_and_smoke_go_on() {
    let mut session = session::open(session::app(), WIDTH, HEIGHT);
    session.step(60, FRAME);
    let energies: Vec<f32> = (0..360)
        .map(|_| {
            session.step(1, FRAME);
            light(session.world()).energy
        })
        .collect();
    let (low, high) = energies
        .iter()
        .fold((f32::MAX, 0.0_f32), |(low, high), &e| {
            (low.min(e), high.max(e))
        });
    assert!(high > low * 1.15, "it flickers: {low} to {high}");
    assert!(low > high * 0.6, "gently: {low} to {high}");
    let quickest = energies
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max);
    assert!(quickest < high * 0.08, "no flash: {quickest} in a frame");
    for name in ["Torch Flame", "Torch Smoke"] {
        let world = session.world();
        let emitter = world
            .get::<ParticleEmitter3D>(named(world, name))
            .expect("an emitter");
        assert!(emitter.alive() > 5, "{name}: {}", emitter.alive());
        assert!(emitter.alive() < emitter.max_particles as usize, "{name}");
    }
}

/// How bright a square of `shot` about (`x`, `y`) is, 0 to 255.
fn brightness(shot: &Screenshot, x: u32, y: u32) -> f32 {
    const HALF: u32 = 4;
    let mut sum = 0u32;
    for py in y - HALF..y + HALF {
        for px in x - HALF..x + HALF {
            let [r, g, b, _] = shot.pixel(px, py).expect("inside the picture");
            sum += u32::from(r) + u32::from(g) + u32::from(b);
        }
    }
    sum as f32 / (3 * 4 * HALF * HALF) as f32
}

/// The yard by the torch alone, seen from over the ground before it: no
/// sun, next to no sky, and a crate between the torch and what the
/// picture's middle sees.
fn night(session: &mut Headless) {
    let world = session.world_mut();
    for name in ["Torch Flame", "Torch Smoke", "Sun"] {
        let entity = named(world, name);
        if name == "Sun" {
            world
                .get_mut::<DirectionalLight3D>(entity)
                .expect("the sun")
                .energy = 0.0;
        } else {
            world.remove::<ParticleEmitter3D>(entity);
        }
    }
    let skies: Vec<_> = world.query::<Environment3D>().map(|(e, _)| e).collect();
    for sky in skies {
        if let Some(sky) = world.get_mut::<Environment3D>(sky) {
            sky.ambient = Ambient3D::Color([0.02; 3]);
        }
    }
    let crate_ = named(world, "Crate 1");
    world.insert(crate_, Transform3D::from_translation(CRATE));
    let camera = named(world, "Camera");
    world.remove::<CameraFollow3D>(camera);
    // Straight down on the ground, the torch to its right.
    let above = Transform3D::from_translation(Vec3::new(8.0, 6.0, -4.0))
        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
    world.insert(camera, above);
}

/// Two metres out from the wall the torch is on.
const CRATE: Vec3 = Vec3::new(9.5, 0.5, -4.0);

#[test]
fn a_crate_before_the_torch_darkens_the_ground_behind_it() {
    let mut witness = session::Witness::new("torch");
    let mut session = session::open(session::app(), WIDTH, HEIGHT);
    session.step(1, FRAME);
    night(&mut session);
    session.step(2, FRAME);
    let Some(shaded) = session::screenshot(&mut session, &mut witness, "shaded", WIDTH, HEIGHT)
    else {
        return;
    };
    let lamp = named(session.world(), LIGHT);
    session
        .world_mut()
        .get_mut::<PointLight3D>(lamp)
        .expect("the light")
        .shadows = None;
    let bare = session::screenshot(&mut session, &mut witness, "bare", WIDTH, HEIGHT)
        .expect("it drew before");

    // The picture's middle is the ground at x 8, a metre behind the crate's
    // far side; a third of the way up it is the same ground, off to a side.
    let (x, y) = (WIDTH / 2, HEIGHT / 2);
    let (dark, lit) = (brightness(&shaded, x, y), brightness(&bare, x, y));
    assert!(
        lit > dark * 1.5 && lit > dark + 15.0,
        "{dark} against {lit}"
    );
    let (one, other) = (
        brightness(&shaded, x, HEIGHT / 6),
        brightness(&bare, x, HEIGHT / 6),
    );
    assert!((one - other).abs() < 6.0, "off to a side: {one}, {other}");
}
