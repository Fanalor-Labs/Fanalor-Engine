use fanalor_render::glam::{Affine3A, Quat, UVec2, Vec2, Vec3};
use fanalor_render::render3d::View3D;

use super::quad::{facing, model, quad_axes, quad_normal, quad_size};
use super::*;

/// A camera at `eye` looking at the origin, `up` its rough up.
fn looking(eye: Vec3, up: Vec3) -> View3D {
    let forward = (Vec3::ZERO - eye).normalize();
    // A camera looks down its −Z: its +Z is back.
    let back = -forward;
    let right = up.cross(back).normalize();
    let up = back.cross(right);
    let rotation = Quat::from_mat3(&fanalor_render::glam::Mat3::from_cols(right, up, back));
    View3D::perspective(
        Affine3A::from_rotation_translation(rotation, eye),
        1.0,
        1.0,
        0.1,
        None,
    )
}

fn degrees_between(a: Vec3, b: Vec3) -> f32 {
    a.normalize()
        .dot(b.normalize())
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

/// Camera positions round a sphere, and a few awkward ones: straight
/// above, straight below, along each axis.
fn eyes() -> Vec<Vec3> {
    let mut eyes = vec![
        Vec3::new(0.0, 9.0, 0.0),
        Vec3::new(0.0, -9.0, 0.0),
        Vec3::new(9.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, -9.0),
    ];
    for i in 0..12 {
        for j in 1..8 {
            let yaw = i as f32 * std::f32::consts::TAU / 12.0;
            let pitch = -1.5 + j as f32 * 3.0 / 8.0;
            eyes.push(
                Vec3::new(
                    pitch.cos() * yaw.sin(),
                    pitch.sin(),
                    pitch.cos() * yaw.cos(),
                ) * 7.0,
            );
        }
    }
    eyes
}

#[test]
fn a_full_billboard_faces_the_camera_from_any_angle() {
    // Placed turned and moved: a billboard drops its rotation.
    let placement = Affine3A::from_scale_rotation_translation(
        Vec3::new(2.0, 3.0, 1.0),
        Quat::from_euler(fanalor_render::glam::EulerRot::YXZ, 0.7, -0.4, 1.1),
        Vec3::new(0.3, -0.2, 0.1),
    );
    for eye in eyes() {
        // Up the world's Y, unless looking along it.
        let up = if eye.x.abs() + eye.z.abs() < 1e-3 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let view = looking(eye, up);
        let m = model(placement, Vec2::new(0.64, 0.32), Billboard3D::Full, &view);
        let back = super::quad::camera_rotation(&view) * Vec3::Z;
        let off = degrees_between(quad_normal(&m), back);
        assert!(off < 0.1, "from {eye}: {off}°");
        // And it is upright on screen: its up is the camera's.
        let (_, quad_up) = quad_axes(&m);
        let camera_up = super::quad::camera_rotation(&view) * Vec3::Y;
        assert!(degrees_between(quad_up, camera_up) < 0.1, "from {eye}");
    }
}

#[test]
fn a_y_axis_billboard_turns_toward_the_camera_and_stays_upright() {
    let placement = Affine3A::from_rotation_translation(Quat::from_rotation_z(0.6), Vec3::X);
    for eye in eyes() {
        let up = if eye.x.abs() + eye.z.abs() < 1e-3 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let view = looking(eye, up);
        let m = model(placement, Vec2::ONE, Billboard3D::YAxis, &view);
        let (right, quad_up) = quad_axes(&m);
        assert!(
            degrees_between(quad_up, Vec3::Y) < 0.1,
            "from {eye}: up {quad_up}"
        );
        assert!(right.y.abs() < 1e-5, "from {eye}: right {right}");
        let normal = quad_normal(&m);
        let back = super::quad::camera_rotation(&view) * Vec3::Z;
        let flat = Vec3::new(back.x, 0.0, back.z);
        if flat.length() > 1e-3 {
            let off = degrees_between(normal, flat);
            assert!(off < 0.1, "from {eye}: {off}°");
        }
    }
}

#[test]
fn looking_straight_down_a_y_axis_billboard_faces_against_the_camera_up() {
    let view = looking(Vec3::new(0.0, 5.0, 0.0), Vec3::NEG_Z);
    let turned = facing(Billboard3D::YAxis, Quat::IDENTITY, &view);
    // The camera's up is −Z: the sprite faces +Z.
    assert!(degrees_between(turned * Vec3::Z, Vec3::Z) < 0.1);
}

#[test]
fn an_unturned_sprite_faces_its_entitys_plus_z_upright() {
    let view = looking(Vec3::new(3.0, 1.0, 5.0), Vec3::Y);
    let m = model(
        Affine3A::IDENTITY,
        Vec2::new(1.0, 2.0),
        Billboard3D::None,
        &view,
    );
    assert!(degrees_between(quad_normal(&m), Vec3::Z) < 1e-3);
    let (right, up) = quad_axes(&m);
    assert!((right - Vec3::X).length() < 1e-6, "{right}");
    assert!((up - Vec3::new(0.0, 2.0, 0.0)).length() < 1e-6, "{up}");
}

#[test]
fn the_pixel_size_gives_the_world_size() {
    // A 64 × 32 frame at the default 0.01 m a texel: 0.64 × 0.32 m.
    let size = quad_size(UVec2::new(64, 32), DEFAULT_PIXEL_SIZE);
    assert!((size - Vec2::new(0.64, 0.32)).length() < 1e-6, "{size}");
    // Drawn, under a scale of 2: the quad's corners 1.28 × 0.64 m apart.
    let view = looking(Vec3::new(0.0, 0.0, 5.0), Vec3::Y);
    let m = model(
        Affine3A::from_scale(Vec3::splat(2.0)),
        size,
        Billboard3D::Full,
        &view,
    );
    let corner = |u: f32, v: f32| m.transform_point3(Vec3::new(u, 0.0, v));
    let width = corner(0.5, 0.0).distance(corner(-0.5, 0.0));
    let height = corner(0.0, -0.5).distance(corner(0.0, 0.5));
    assert!((width - 1.28).abs() < 1e-5, "{width}");
    assert!((height - 0.64).abs() < 1e-5, "{height}");
    // The pixel size asked: 0.05 m a texel, 3.2 × 1.6 m.
    let big = quad_size(UVec2::new(64, 32), 0.05);
    assert!((big - Vec2::new(3.2, 1.6)).length() < 1e-5);
}

#[test]
fn a_sprite_is_written_short_and_reads_back() {
    let plain = Sprite3D::default();
    let text = ron::to_string(&plain).expect("serialises");
    assert_eq!(text, "()");
    assert_eq!(ron::from_str::<Sprite3D>(&text).expect("parses"), plain);
    let tree = Sprite3D {
        frame: 3,
        pixel_size: 0.02,
        shaded: true,
        double_sided: false,
        cast_shadows: false,
        ..Sprite3D::new(AssetPath::new("sprites/tree.png").expect("a path"))
            .with_billboard(Billboard3D::YAxis)
            .with_alpha(SpriteAlpha3D::Blend)
    };
    let text = ron::to_string(&tree).expect("serialises");
    assert_eq!(ron::from_str::<Sprite3D>(&text).expect("parses"), tree);
    assert!(text.contains("billboard:YAxis"), "{text}");
    assert!(!tree.casts_shadows());
    assert!(Sprite3D::default().casts_shadows());
    assert!(Sprite3D {
        pixel_size: 0.0,
        ..Sprite3D::default()
    }
    .usable_pixel_size()
    .is_none());
}
