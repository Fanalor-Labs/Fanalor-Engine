//! The fountain sits under the footsteps: heard from as close as the
//! camera — the listener — gets to it, its loop is quieter than a footstep
//! heard from as far as the camera gets from the feet, by ear — each
//! clip's level A-weighted, then its source's volume and the engine's own
//! falloff over the distance applied, as the mixer applies them.
//!
//! The camera swings over the basin, so the closest it gets is straight
//! above the water, its arm's radius over the basin's top (the arm keeps
//! that far from what it meets); the farthest from the feet is its whole
//! arm past the pivot it orbits — the player's origin plus the camera's
//! offset — plus the pivot's distance to the shin a footstep is played
//! at, below that origin.
//!
//! A-weighted because the two clips are nothing alike: a footstep's thump
//! is 45–120 Hz, which an ear (and a phone's speaker) hears some 20 dB
//! quieter than its plain level says — which is why it has a heel's tap at
//! 1–4 kHz — and the fountain is noise from 150 Hz to 2 kHz, heard at
//! about its plain level. Measured by plain level, a fountain at 0.8
//! seemed under the footsteps; played, it drowned them.

use std::path::Path;

use fanalor_assets::{AssetPath, ModelImport};
use fanalor_audio::spatial;
use fanalor_render::glam::Vec3;
use fanalor_scene::{
    AudioSource, CameraFollow3D, Collider3D, ColliderShape3D, FollowMode3D, WorldTransforms3D,
};

#[path = "support/session.rs"]
mod session;

/// How far under a footstep's loudest moment the fountain's level sits,
/// in decibels, at the closest the camera gets to it.
const UNDER_THE_FOOTSTEPS: f32 = 3.0;

/// Samples a window of the level is measured over: 46 ms at 22 050 Hz.
const WINDOW: usize = 1024;

/// IEC 61672's A-weighting at `f` Hz, as a gain: 1 at 1 kHz.
fn a_weight(f: f32) -> f32 {
    let f2 = f * f;
    let ra = 12194f32.powi(2) * f2 * f2
        / ((f2 + 20.6f32.powi(2))
            * ((f2 + 107.7f32.powi(2)) * (f2 + 737.9f32.powi(2))).sqrt()
            * (f2 + 12194f32.powi(2)));
    ra * 10f32.powf(2.0 / 20.0)
}

/// The A-weighted RMS of each Hann window of `samples`, half overlapping:
/// a direct DFT per window, each bin weighted, by Parseval.
fn weighted_levels(samples: &[f32], rate: u32) -> Vec<f32> {
    let n = WINDOW;
    let hann: Vec<f32> = (0..n)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())
        .collect();
    let power: f32 = hann.iter().map(|w| w * w).sum();
    let (cos, sin): (Vec<f32>, Vec<f32>) = (0..n)
        .map(|i| {
            let angle = std::f32::consts::TAU * i as f32 / n as f32;
            (angle.cos(), angle.sin())
        })
        .unzip();
    let weights: Vec<f32> = (0..=n / 2)
        .map(|k| a_weight(k as f32 * rate as f32 / n as f32))
        .collect();
    let mut levels = Vec::new();
    let mut start = 0;
    while start + n <= samples.len() {
        let x: Vec<f32> = (0..n).map(|i| samples[start + i] * hann[i]).collect();
        let mut energy = 0.0;
        for (k, weight) in weights.iter().enumerate() {
            let (mut re, mut im) = (0.0, 0.0);
            for (i, value) in x.iter().enumerate() {
                let turn = (k * i) % n;
                re += value * cos[turn];
                im -= value * sin[turn];
            }
            let both_sides = if k == 0 || k == n / 2 { 1.0 } else { 2.0 };
            energy += both_sides * (re * re + im * im) * weight * weight;
        }
        levels.push((energy / n as f32 / power).sqrt());
        start += n / 2;
    }
    levels
}

fn decibels(gain: f32) -> f32 {
    20.0 * gain.log10()
}

/// The clip at `path` under the asset root, mono, and its rate.
fn clip(path: &str) -> (Vec<f32>, u32) {
    let clip = fanalor_audio::decode(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join(path),
    )
    .unwrap_or_else(|e| panic!("{path} decodes: {e}"));
    assert_eq!(clip.channels(), 1, "{path} is mono");
    (clip.samples().to_vec(), clip.rate())
}

#[test]
fn the_fountain_at_its_closest_is_quieter_than_a_footstep_at_its_farthest() {
    let mut session = session::open(session::app(), 640, 360);
    // The game spawns its player on its first turn.
    session.step(1, session::FRAME);
    let world = session.world();
    let source = |name: &str| {
        world
            .get::<AudioSource>(session::named(world, name))
            .unwrap_or_else(|| panic!("{name} has a sound"))
            .clone()
    };
    let fountain = source("Fountain");
    // A footstep is the `Walk` clip's footfall sound, played at a shin.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let model = AssetPath::new("models/character.gltf").expect("valid");
    let import = ModelImport::read(&root, &model).expect("the character's settings");
    let feet = import.events["Walk"][0]
        .sound
        .clone()
        .expect("a footfall's sound");
    let placed = WorldTransforms3D::from_world(world);
    let at = |name: &str| {
        placed
            .get(session::named(world, name))
            .unwrap_or_else(|| panic!("{name} is placed"))
    };
    // The basin is the level's `UCX_Fountain_01` hull (stage 174): its top is
    // its mesh's, loaded headless because a collider names it.
    let basin = session::named(world, "Fountain_01");
    let top = match world.get::<Collider3D>(basin).map(|c| &c.shape) {
        Some(ColliderShape3D::Mesh { mesh, convex: true }) => {
            let bounds = session
                .meshes()
                .and_then(|meshes| meshes.bounds_of(mesh))
                .expect("the basin's mesh is loaded");
            at("Fountain_01").transform_point3(bounds.max * Vec3::Y).y
        }
        other => panic!("the basin is a hull: {other:?}"),
    };
    let (arm, arm_radius, pivot) = world
        .query::<CameraFollow3D>()
        .find_map(|(_, follow)| match follow.mode {
            FollowMode3D::ThirdPerson {
                distance,
                arm_radius,
            } => Some((distance, arm_radius, follow.offset)),
            FollowMode3D::FirstPerson => None,
        })
        .expect("a third-person camera");
    // Where a shin sits in the player, standing: the steps are heard from
    // there, the camera hangs off the pivot at `offset`.
    let feet_local = Vec3::from(at("ShinL").translation - at("Player").translation);
    // Straight over the water, the arm's radius above the basin's top.
    let closest = (top + arm_radius - at("Fountain").translation.y).max(0.0);
    // The whole arm out from the pivot, and the pivot to the feet.
    let farthest = arm + (pivot - feet_local).length();

    let (water, rate) = clip("sounds/fountain.wav");
    let levels = weighted_levels(&water, rate);
    assert!(!levels.is_empty(), "the fountain is longer than one window");
    let water_level = (levels.iter().map(|l| l * l).sum::<f32>() / levels.len() as f32).sqrt();
    let (step, rate) = clip("sounds/footstep.wav");
    let step_levels = weighted_levels(&step, rate);
    assert!(
        !step_levels.is_empty(),
        "a footstep is longer than one window"
    );
    let step_level = step_levels.into_iter().fold(0.0, f32::max);

    let heard_water = decibels(water_level)
        + decibels(fountain.volume)
        + decibels(spatial::attenuation(closest, fountain.range));
    let heard_step = decibels(step_level)
        + decibels(feet.volume)
        + decibels(spatial::attenuation(farthest, feet.range));
    eprintln!(
        "fountain {:.1} dB(A) at volume {}, {heard_water:.1} from {closest:.2} m; footstep \
         {:.1} dB(A) at its loudest, volume {}, {heard_step:.1} from {farthest:.2} m",
        decibels(water_level),
        fountain.volume,
        decibels(step_level),
        feet.volume,
    );
    assert!(
        heard_water <= heard_step - UNDER_THE_FOOTSTEPS,
        "the fountain at its closest is {heard_water:.1} dB(A), a footstep at its farthest \
         {heard_step:.1}: it should be {UNDER_THE_FOOTSTEPS} dB under"
    );
}
