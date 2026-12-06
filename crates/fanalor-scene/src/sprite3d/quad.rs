//! Where a [`Sprite3D`](super::Sprite3D)'s quad is: its size from the
//! frame and the pixel size, its model from the entity's placement and,
//! for a billboard, the camera drawing it.
//!
//! The quad is `builtin:plane` — a 1 m square in XZ facing +Y, its
//! image's up along −Z — turned a quarter about X so it faces +Z with its
//! image upright, then scaled to the frame: no mesh of its own, so the
//! sprites share the plane's buffers and its tangents.

use std::f32::consts::FRAC_PI_2;

use fanalor_render::glam::{Affine3A, Mat3, Quat, UVec2, Vec2, Vec3};
use fanalor_render::render3d::View3D;

use super::Billboard3D;

/// The quad's size in metres before its entity's scale: `texels` times
/// `pixel_size`.
pub fn quad_size(texels: UVec2, pixel_size: f32) -> Vec2 {
    texels.as_vec2() * pixel_size
}

/// The camera's rotation in the world, out of `view`'s world-to-eye
/// matrix: its −Z is where it looks, its +Y its up.
pub fn camera_rotation(view: &View3D) -> Quat {
    let eye_to_world = Mat3::from_mat4(view.view).transpose();
    Quat::from_mat3(&eye_to_world).normalize()
}

/// Which way a sprite placed at `rotation` faces under `billboard`, seen
/// through `view`: its own rotation, the camera's (`Full`, lying in the
/// view plane), or a turn about the world's Y toward the camera's back
/// (`YAxis`, upright). Looking straight down, `YAxis` faces against the
/// camera's up — the limit as the camera tips down to there.
pub fn facing(billboard: Billboard3D, rotation: Quat, view: &View3D) -> Quat {
    match billboard {
        Billboard3D::None => rotation,
        Billboard3D::Full => camera_rotation(view),
        Billboard3D::YAxis => {
            let camera = camera_rotation(view);
            let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
            let back = flat(camera * Vec3::Z);
            let toward = if back.length_squared() > 1e-8 {
                back
            } else {
                -flat(camera * Vec3::Y)
            };
            if toward.length_squared() <= 1e-12 {
                return Quat::IDENTITY;
            }
            Quat::from_rotation_y(toward.x.atan2(toward.z))
        }
    }
}

/// The model drawing `builtin:plane` as a sprite `size` metres across at
/// `placement` (its world matrix), turned as `billboard` says toward
/// `view`. A billboard keeps its placement's translation and scale and
/// drops its rotation — its parents' included — as Godot's and Unity's do.
pub fn model(placement: Affine3A, size: Vec2, billboard: Billboard3D, view: &View3D) -> Affine3A {
    let quad =
        Affine3A::from_rotation_x(FRAC_PI_2) * Affine3A::from_scale(Vec3::new(size.x, 1.0, size.y));
    match billboard {
        Billboard3D::None => placement * quad,
        _ => {
            let (scale, rotation, translation) = placement.to_scale_rotation_translation();
            let facing = facing(billboard, rotation, view);
            Affine3A::from_scale_rotation_translation(scale, facing, translation) * quad
        }
    }
}

/// The drawn quad's right and up in the world — its image's +U and up —
/// at their lengths: the quad `model` places is their span.
pub fn quad_axes(model: &Affine3A) -> (Vec3, Vec3) {
    (
        model.transform_vector3(Vec3::X),
        model.transform_vector3(Vec3::NEG_Z),
    )
}

/// The drawn quad's front, unit length: the way its picture faces.
pub fn quad_normal(model: &Affine3A) -> Vec3 {
    let (right, up) = quad_axes(model);
    right.cross(up).normalize_or_zero()
}
