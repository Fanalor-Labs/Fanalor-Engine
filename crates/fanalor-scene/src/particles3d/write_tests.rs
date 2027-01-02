//! An emitter's particles as the GPU is given them.

use fanalor_render::glam::{Affine3A, Quat};
use fanalor_render::render3d::{ParticleInstance3D, View3D};

use super::*;

/// From `eye` toward `target`.
fn view_from(eye: Vec3, target: Vec3) -> View3D {
    let forward = (target - eye).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let turn = Quat::from_mat3(&fanalor_render::glam::Mat3::from_cols(
        right,
        right.cross(forward),
        -forward,
    ));
    View3D::perspective(
        Affine3A::from_rotation_translation(turn, eye),
        1.0,
        1.0,
        0.1,
        None,
    )
}

fn born(position: Vec3, velocity: Vec3) -> Particle3D {
    Particle3D {
        position,
        velocity,
        age: 0.5,
        lifetime: 1.0,
        rotation: 0.0,
        spin: 0.0,
    }
}

fn holding(particles: Vec<Particle3D>) -> ParticleEmitter3D {
    let mut emitter = ParticleEmitter3D {
        size: (1.0, 1.0),
        color_end: [1.0; 4],
        ..ParticleEmitter3D::default()
    };
    emitter.state.particles = particles;
    emitter
}

const HERE: Placed = Placed {
    place: Affine3A::IDENTITY,
    tint: [1.0; 4],
};

fn written(emitter: &ParticleEmitter3D, placed: &Placed, view: &View3D) -> Vec<ParticleInstance3D> {
    let mut out = Vec::new();
    write(emitter, placed, view, None, &mut Vec::new(), &mut out);
    out
}

fn axes(instance: &ParticleInstance3D) -> (Vec3, Vec3) {
    (Vec3::from(instance.right), Vec3::from(instance.up))
}

#[test]
fn alpha_is_written_back_to_front_and_added_light_as_it_is() {
    let view = view_from(Vec3::ZERO, Vec3::NEG_Z);
    let depths = [-3.0, 4.0, -9.0, -1.0, -5.0, -3.5];
    let mut emitter = holding(
        depths
            .iter()
            .map(|&z| born(Vec3::new(0.0, 0.0, z), Vec3::ZERO))
            .collect(),
    );
    let z = |emitter: &_| -> Vec<f32> {
        written(emitter, &HERE, &view)
            .iter()
            .map(|i| i.position[2])
            .collect()
    };
    assert_eq!(
        z(&emitter),
        [-9.0, -5.0, -3.5, -3.0, -1.0, 4.0],
        "one behind the eye, where depths are negative, is the last"
    );
    emitter.blend = ParticleBlend3D::Additive;
    assert_eq!(z(&emitter), depths);
}

#[test]
fn each_facing_turns_the_quad_its_way() {
    let eye = Vec3::new(4.0, 6.0, 5.0);
    let view = view_from(eye, Vec3::ZERO);
    let velocity = Vec3::new(3.0, 0.0, 0.0);
    let mut emitter = holding(vec![born(Vec3::ZERO, velocity)]);
    let mut facing = |facing| {
        emitter.facing = facing;
        axes(&written(&emitter, &HERE, &view)[0])
    };
    let (right, up) = facing(ParticleFacing3D::Camera);
    assert!(right.dot(view.forward).abs() < 1e-5 && up.dot(view.forward).abs() < 1e-5);
    assert!((right.length() - 0.5).abs() < 1e-5 && (up.length() - 0.5).abs() < 1e-5);

    let (right, up) = facing(ParticleFacing3D::YAxis);
    assert!((up - Vec3::Y * 0.5).length() < 1e-5, "upright: {up}");
    let normal = right.cross(up).normalize();
    let level = Vec3::new(eye.x, 0.0, eye.z).normalize();
    assert!(normal.dot(level) > 0.999, "toward the camera: {normal}");

    let (right, up) = facing(ParticleFacing3D::Ground);
    assert_eq!((right, up), (Vec3::X * 0.5, Vec3::NEG_Z * 0.5));

    let (right, up) = facing(ParticleFacing3D::Motion { stretch: 0.5 });
    // Its size, and what it covers in half a second along the way.
    let top = up - Vec3::X * 0.75;
    assert!((top.length() - 0.5).abs() < 1e-5 && top.dot(eye).abs() < 1e-4);
    assert!(top.x > 0.0 && up.cross(right).dot(eye).abs() > 1.0, "{up}");
    assert!((right.length() - 0.5).abs() < 1e-5 && right.dot(eye).abs() < 1e-4);
}

#[test]
fn a_still_one_along_its_motion_faces_the_camera() {
    let view = view_from(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    for velocity in [Vec3::ZERO, Vec3::Z * 3.0] {
        let mut emitter = holding(vec![born(Vec3::ZERO, velocity)]);
        emitter.facing = ParticleFacing3D::Motion { stretch: 1.0 };
        let (right, up) = axes(&written(&emitter, &HERE, &view)[0]);
        assert!((right - Vec3::X * 0.5).length() < 1e-5, "{right}");
        assert!((up - Vec3::Y * 0.5).length() < 1e-5, "{up}");
    }
}

/// Rain seen from above: near the middle of the picture a drop comes ever
/// straighter at the eye.
#[test]
fn one_coming_at_the_eye_shrinks_to_a_dot_and_no_further() {
    let eye = Vec3::new(0.0, 0.0, 5.0);
    let view = view_from(eye, Vec3::ZERO);
    let (speed, stretch) = (10.0, 0.2);
    let mut before = 0.5;
    for tenth in 0..=200 {
        let angle = (tenth as f32 * 0.1).to_radians();
        let velocity = Vec3::new(angle.sin(), 0.0, angle.cos()) * speed;
        let mut emitter = holding(vec![born(Vec3::ZERO, velocity)]);
        emitter.facing = ParticleFacing3D::Motion { stretch };
        let (right, up) = axes(&written(&emitter, &HERE, &view)[0]);
        // What the eye sees of each: what lies across its line of sight.
        let seen = |v: Vec3| v.reject_from(eye).length();
        assert!((seen(right) - 0.5).abs() < 1e-4, "{tenth}: {right}");
        let length = seen(up);
        let want = 0.5 + angle.sin() * speed * stretch * 0.5;
        assert!((length - want).abs() < 1e-4, "{tenth}: {length} {want}");
        // A tenth of a degree is no jump.
        assert!(
            (length - before).abs() < 2.5e-3,
            "{tenth}: {before} {length}"
        );
        before = length;
    }
}

#[test]
fn it_turns_in_its_plane_by_its_angle() {
    let view = view_from(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    let mut particle = born(Vec3::ZERO, Vec3::ZERO);
    particle.rotation = std::f32::consts::FRAC_PI_2;
    let (right, up) = axes(&written(&holding(vec![particle]), &HERE, &view)[0]);
    assert!((right - Vec3::Y * 0.5).length() < 1e-5, "{right}");
    assert!((up - Vec3::NEG_X * 0.5).length() < 1e-5, "{up}");
}

#[test]
fn size_colour_and_alpha_follow_the_life_and_the_tint() {
    let view = view_from(Vec3::ZERO, Vec3::NEG_Z);
    let mut emitter = holding(vec![born(Vec3::NEG_Z, Vec3::ZERO)]);
    emitter.size = (1.0, 3.0);
    emitter.size_curve = Some(Curve::constant(0.5));
    emitter.color_start = [4.0, 0.0, 0.0, 1.0];
    emitter.color_end = [0.0, 2.0, 0.0, 0.0];
    emitter.alpha_curve = Some(Curve::constant(0.5));
    emitter.lit = true;
    let placed = Placed {
        place: Affine3A::from_scale(Vec3::new(1.0, 2.0, 1.0)),
        tint: [0.5, 1.0, 1.0, 1.0],
    };
    let one = written(&emitter, &placed, &view)[0];
    assert!(
        (axes(&one).0.length() - 1.0).abs() < 1e-5,
        "2 × ½ × 2, halved"
    );
    assert_eq!(one.color, [1.0, 1.0, 0.0, 0.25]);
    assert_eq!(
        one.flags,
        ParticleInstance3D::LIT | ParticleInstance3D::ROUND
    );
    // What shows nothing is not sent.
    emitter.size_curve = Some(Curve::constant(0.0));
    assert!(written(&emitter, &placed, &view).is_empty());
    emitter.size_curve = None;
    emitter.color_start[3] = f32::NAN;
    assert!(written(&emitter, &placed, &view).is_empty());
}

#[test]
fn the_bounds_hold_every_corner_however_it_is_turned() {
    let view = view_from(Vec3::new(3.0, 2.0, 5.0), Vec3::ZERO);
    for facing in ParticleFacing3D::ALL {
        let mut emitter = holding(vec![
            born(Vec3::ZERO, Vec3::new(5.0, 5.0, 0.0)),
            born(Vec3::new(2.0, -1.0, 0.5), Vec3::ZERO),
        ]);
        emitter.facing = facing;
        emitter.state.particles[1].rotation = 0.8;
        let around = bounds(&emitter, &HERE).expect("two alive");
        for one in written(&emitter, &HERE, &view) {
            let (right, up) = axes(&one);
            for (x, y) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let corner = one.middle() + right * x + up * y;
                assert!(
                    corner.cmpge(around.min - 1e-4).all() && corner.cmple(around.max + 1e-4).all(),
                    "{facing:?}: {corner} {around:?}"
                );
            }
        }
    }
    assert!(bounds(&holding(Vec::new()), &HERE).is_none());
}

#[test]
fn a_soft_emitter_s_particles_say_over_how_many_metres() {
    let placed = Placed {
        place: Affine3A::from_scale(Vec3::splat(3.0)),
        tint: [1.0; 4],
    };
    let view = view_from(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    let mut emitter = holding(vec![born(Vec3::ZERO, Vec3::ZERO)]);
    let hard = written(&emitter, &placed, &view)[0].flags;
    emitter.soft = 0.25;
    // The world's metres, however large its entity.
    let soft = written(&emitter, &placed, &view)[0].flags;
    assert_eq!(soft, hard | ParticleInstance3D::soft(0.25));
    for none in [0.0, -1.0, f32::NAN] {
        emitter.soft = none;
        assert_eq!(written(&emitter, &placed, &view)[0].flags, hard);
    }
}
