//! An emitter in a scene file: a plain one writes little, an empty one is
//! the default, and every field comes back.

use super::*;
use crate::curve::CurveKey;
use crate::particles::FlipbookTiming;

#[test]
fn a_plain_emitter_is_written_small_and_reads_back() {
    let plain = ParticleEmitter3D::default();
    let text = ron::to_string(&plain).expect("writes");
    for field in [
        "drag",
        "shape",
        "curve",
        "gradient",
        "rotation",
        "angular_velocity",
        "texture",
        "flipbook",
        "facing",
        "blend",
        "lit",
        "soft",
        "one_shot",
        "state",
    ] {
        assert!(!text.contains(field), "{field} in {text}");
    }
    let read: ParticleEmitter3D = ron::from_str(&text).expect("reads");
    assert_eq!(read, plain);
    let empty: ParticleEmitter3D = ron::from_str("()").expect("nothing said is the default");
    assert_eq!(empty, plain);
}

#[test]
fn every_field_round_trips() {
    let emitter = ParticleEmitter3D {
        emitting: false,
        direction: Vec3::ZERO,
        drag: 0.5,
        shape: EmitShape3D::Cone {
            radius: 1.0,
            height: 2.0,
        },
        size_curve: Some(Curve::linear(1.0, 0.0)),
        speed_curve: Some(Curve::new(vec![CurveKey::new(0.5, 2.0)])),
        alpha_curve: Some(Curve::constant(0.5)),
        gradient: Some(Gradient::linear([4.0, 0.5, 0.0, 1.0], [0.2, 0.2, 0.2, 0.0])),
        rotation: (0.0, 1.0),
        angular_velocity: (-2.0, 2.0),
        texture: AssetPath::new("fx/smoke.png").ok(),
        flipbook: Some(Flipbook {
            frames: vec![3, 1, 2],
            timing: FlipbookTiming::PerSecond { fps: 12.0 },
            ..Flipbook::new(AssetPath::new("fx/smoke.atlas.ron").expect("a path"))
        }),
        facing: ParticleFacing3D::Motion { stretch: 0.1 },
        blend: ParticleBlend3D::Additive,
        lit: true,
        soft: 0.5,
        world_space: false,
        one_shot: true,
        ..ParticleEmitter3D::default()
    };
    let text = ron::to_string(&emitter).expect("writes");
    let read: ParticleEmitter3D = ron::from_str(&text).expect("reads");
    assert_eq!(read, emitter, "{text}");
}

#[test]
fn what_is_in_the_air_is_not_written() {
    let mut emitter = ParticleEmitter3D::default();
    emitter.burst(5);
    let text = ron::to_string(&emitter).expect("writes");
    let read: ParticleEmitter3D = ron::from_str(&text).expect("reads");
    assert_eq!(read, ParticleEmitter3D::default());
}
