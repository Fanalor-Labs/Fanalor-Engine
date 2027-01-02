//! What the 3D view draws round a selected camera, light, sound, listener,
//! emitter or decal: the camera's frustum, a point light's and a sound's range
//! spheres, a spot's cone, a sun's arrows, a listener's facing, the shape
//! an emitter's particles are born in, a decal's box and which way it lays —
//! world-space lines, as Godot and Unity draw their gizmos for the
//! selection.
//!
//! Pure: [`segments`] is a list of world-space lines for an entity, and
//! [`lines3d`](super::lines3d) projects them over the picture. The 2D
//! view's twin is `view/overlay.rs` and `view/light.rs`.

mod decals;
mod emitters;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::hierarchy::{self, Dimension};
use fanalor_scene::{
    audio_listener, AudioListener, AudioSource, Camera3D, Decal3D, DirectionalLight3D,
    ParticleEmitter3D, PointLight3D, Projection3D, SpotLight3D, Transform3D,
};

/// One line: two world points and a colour, sRGB with alpha.
pub type Segment3D = (Vec3, Vec3, [u8; 4]);

/// A camera's frustum: white, as Godot's.
pub const CAMERA: [u8; 4] = [235, 235, 235, 200];

/// A light's range and cone: a warm yellow.
pub const LIGHT: [u8; 4] = [255, 214, 92, 200];

/// Where an emitter's particles are born: a pale violet.
pub const EMITTER: [u8; 4] = [214, 160, 255, 200];

/// A decal's box: a pale green.
pub const DECAL: [u8; 4] = [150, 230, 170, 200];

/// A sound's range: a cool blue.
pub const SOUND: [u8; 4] = [110, 180, 255, 200];

/// How far a frustum is drawn when its camera has no far plane, or one
/// further than this, metres: the shape is what matters, and a far plane
/// a kilometre out would draw lines across the whole view.
pub const FRUSTUM_REACH: f32 = 25.0;

/// A sun's arrows' length, metres.
pub const SUN_ARROW: f32 = 1.5;

/// A listener's facing arrow's length, metres; its ears' bar is a third
/// of it across.
pub const EARS_ARROW: f32 = 1.0;

/// How many straight pieces stand in for a circle.
const CIRCLE_SEGMENTS: usize = 48;

/// The lines drawn round `entity`, whose frame is `aspect` wide over high
/// (a camera's frustum is its picture's shape): empty for an entity
/// placed in no 3D frame, or with none of the components drawn.
///
/// A camera's and a light's need the entity's own `Transform3D`. A
/// source's and a listener's need only that the runtime hears it in 3D
/// ([`audio_listener::heard_in`]): ears on a transformless child of the
/// camera are drawn at the camera's frame, as they are heard.
pub fn segments(world: &World, entity: Entity, aspect: f32) -> Vec<Segment3D> {
    let mut out = Vec::new();
    let own = world.get::<Transform3D>(entity).is_some();
    let heard = audio_listener::heard_in(world, entity) == Dimension::D3;
    if !own && !heard {
        return out;
    }
    let placed = Transform3D::from_matrix(hierarchy::world_matrix_3d(world, entity));
    let (at, turn) = (placed.translation, placed.rotation.normalize());
    if !at.is_finite() || !turn.is_finite() {
        return out;
    }
    if heard {
        audio(&mut out, world, entity, at, turn);
    }
    if !own {
        return out;
    }
    if let Some(camera) = world.get::<Camera3D>(entity) {
        frustum(&mut out, at, turn, &camera.projection, aspect);
    }
    if let Some(light) = world.get::<PointLight3D>(entity) {
        sphere(&mut out, at, light.range, LIGHT);
    }
    if let Some(light) = world.get::<SpotLight3D>(entity) {
        cone(&mut out, at, turn, light.range, light.outer_angle, LIGHT);
        let faint = [LIGHT[0], LIGHT[1], LIGHT[2], LIGHT[3] / 2];
        cone(
            &mut out,
            at,
            turn,
            light.range,
            light.inner_angle.min(light.outer_angle),
            faint,
        );
    }
    if world.get::<DirectionalLight3D>(entity).is_some() {
        sun(&mut out, at, turn);
    }
    if let Some(emitter) = world.get::<ParticleEmitter3D>(entity) {
        emitters::shape(&mut out, emitter, hierarchy::world_matrix_3d(world, entity));
    }
    if let Some(decal) = world.get::<Decal3D>(entity) {
        decals::reach(&mut out, decal, hierarchy::world_matrix_3d(world, entity));
    }
    out
}

/// A source's range sphere and a listener's ears and facing, at `at`
/// turned by `turn`.
fn audio(out: &mut Vec<Segment3D>, world: &World, entity: Entity, at: Vec3, turn: Quat) {
    if let Some(source) = world.get::<AudioSource>(entity) {
        // Range 0 is not positional: heard everywhere, so no sphere.
        sphere(out, at, source.range, SOUND);
    }
    if world.get::<AudioListener>(entity).is_some() {
        ears(out, at, turn);
    }
}

/// The frustum from the near plane to the far one (or [`FRUSTUM_REACH`]).
fn frustum(out: &mut Vec<Segment3D>, at: Vec3, turn: Quat, projection: &Projection3D, aspect: f32) {
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    };
    let (near, far, half_height): (f32, f32, Box<dyn Fn(f32) -> f32>) = match *projection {
        Projection3D::Perspective {
            fov_y_degrees,
            near,
            far,
        } => {
            let tan = (fov_y_degrees.clamp(1.0, 179.0).to_radians() * 0.5).tan();
            (
                near,
                far.unwrap_or(f32::INFINITY),
                Box::new(move |d| d * tan),
            )
        }
        Projection3D::Orthographic { size, near, far } => (near, far, Box::new(move |_| size)),
    };
    let near = if near.is_finite() && near > 0.0 {
        near
    } else {
        0.01
    };
    let far = far.min(FRUSTUM_REACH).max(near);
    let face = |d: f32| {
        let h = half_height(d);
        let w = h * aspect;
        [(-w, -h), (w, -h), (w, h), (-w, h)].map(|(x, y)| at + turn * Vec3::new(x, y, -d))
    };
    let (n, f) = (face(near), face(far));
    for i in 0..4 {
        let j = (i + 1) % 4;
        out.push((n[i], n[j], CAMERA));
        out.push((f[i], f[j], CAMERA));
        out.push((n[i], f[i], CAMERA));
    }
    // Which way is up in its picture: a triangle on the far plane's top.
    let top = (f[2] + f[3]) * 0.5;
    let rise = (f[2] - f[1]).length() * 0.15;
    let peak = top + turn * Vec3::Y * rise;
    out.push((f[3].lerp(top, 0.7), peak, CAMERA));
    out.push((peak, f[2].lerp(top, 0.7), CAMERA));
}

/// Three great circles of `radius` round `at`: nothing for a radius that
/// is not a positive number.
fn sphere(out: &mut Vec<Segment3D>, at: Vec3, radius: f32, color: [u8; 4]) {
    if !(radius.is_finite() && radius > 0.0) {
        return;
    }
    for (u, v) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
        circle(out, at, u * radius, v * radius, color);
    }
}

/// A spot's cone: `range` metres along its −Z, `angle` degrees out — its
/// rim a circle where the slant reaches `range`, so 90° is a disc rather
/// than a cone of infinite radius.
fn cone(out: &mut Vec<Segment3D>, at: Vec3, turn: Quat, range: f32, angle: f32, color: [u8; 4]) {
    if !(range.is_finite() && range > 0.0 && angle.is_finite()) {
        return;
    }
    let angle = angle.clamp(0.0, 90.0).to_radians();
    let centre = at + turn * Vec3::NEG_Z * (range * angle.cos());
    let radius = range * angle.sin();
    let (u, v) = (turn * Vec3::X * radius, turn * Vec3::Y * radius);
    circle(out, centre, u, v, color);
    for rim in [u, v, -u, -v] {
        out.push((at, centre + rim, color));
    }
}

/// A sun's rays: five parallel arrows down its −Z, as Godot draws it.
fn sun(out: &mut Vec<Segment3D>, at: Vec3, turn: Quat) {
    let down = turn * Vec3::NEG_Z;
    let (right, up) = (turn * Vec3::X, turn * Vec3::Y);
    let spread = SUN_ARROW * 0.2;
    for offset in [Vec3::ZERO, right, -right, up, -up] {
        let from = at + offset * spread;
        let to = from + down * SUN_ARROW;
        out.push((from, to, LIGHT));
        let head = SUN_ARROW * 0.15;
        for side in [right, -right] {
            out.push((to, to - down * head + side * head * 0.5, LIGHT));
        }
    }
}

/// A listener seen from above: a bar from its left ear to its right one
/// (its ±X) and an arrow down its −Z, where it faces — which way round
/// the sounds will be heard.
fn ears(out: &mut Vec<Segment3D>, at: Vec3, turn: Quat) {
    let (ahead, right) = (turn * Vec3::NEG_Z, turn * Vec3::X);
    let half = EARS_ARROW / 6.0;
    out.push((at - right * half, at + right * half, SOUND));
    let tip = at + ahead * EARS_ARROW;
    out.push((at, tip, SOUND));
    let head = EARS_ARROW * 0.15;
    for side in [right, -right] {
        out.push((tip, tip - ahead * head + side * head * 0.5, SOUND));
    }
}

/// The twelve edges of a box about the origin.
fn cuboid(out: &mut Vec<Segment3D>, half: Vec3, color: [u8; 4]) {
    let corner = |i: usize| {
        let side = |bit: usize| if i >> bit & 1 == 0 { -1.0 } else { 1.0 };
        half * Vec3::new(side(0), side(1), side(2))
    };
    for from in 0..8 {
        for bit in 0..3 {
            let to = from | 1 << bit;
            if to != from {
                out.push((corner(from), corner(to), color));
            }
        }
    }
}

/// The circle `centre + u·cos t + v·sin t`.
fn circle(out: &mut Vec<Segment3D>, centre: Vec3, u: Vec3, v: Vec3, color: [u8; 4]) {
    let point = |step: usize| {
        let t = step as f32 / CIRCLE_SEGMENTS as f32 * std::f32::consts::TAU;
        centre + u * t.cos() + v * t.sin()
    };
    for step in 0..CIRCLE_SEGMENTS {
        out.push((point(step), point(step + 1), color));
    }
}

#[cfg(test)]
mod tests;
