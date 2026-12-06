//! Pulling a 3D body with the pointer while the scene plays: a 3D mouse
//! joint, the 2D grab's twin ([`crate::grab`]).
//!
//! A press on a dynamic body casts a ray through the 3D world
//! (`query3d::ray`) and puts a `Joint3D` of kind `Mouse` on the body, held
//! where the ray met it, pulled with a thousand times its mass in newtons
//! at 5 Hz, damped 0.7 — Box2D's testbed's numbers, which the 2D grab
//! uses too. The pointer moves the target over the plane through it that
//! faces the view, as Jolt's samples and Bullet's demos drag: the body
//! comes along at the depth it was picked, and turning the view while
//! holding it turns the plane with it.
//!
//! The joint lives on an entity of its own with no `SceneId`: transient,
//! never saved — so Stop lets go of it first, as it does the 2D grab.
//! Let go too when the button is, when the view leaves 3D, and when the
//! body, the joint or the joint's entity is gone (a game despawned it, or
//! the joint broke).

use fanalor_core::egui::{PointerButton, Pos2, Response};
use fanalor_core::{query3d, UiFrame};
use fanalor_ecs::{Entity, World};
use fanalor_physics3d::{PhysicsWorld3D, QueryFilter};
use fanalor_render::glam::Vec3;
use fanalor_scene::format::entity_with_id;
use fanalor_scene::{Joint3D, JointKind3D, SceneId, Transform3D};

use crate::gizmo::screen3d::{Ray3D, Screen3D};

/// Newtons per kilogram the pull may use: the 2D grab's.
const FORCE_PER_KILOGRAM: f32 = 1000.0;

/// How stiff the pull is, and how damped: the 2D grab's.
const HERTZ: f32 = 5.0;
const DAMPING_RATIO: f32 = 0.7;

/// How far a press looks for a body, metres: past any view's far plane
/// worth dragging at.
const REACH: f32 = 1.0e4;

/// The 3D body being pulled, if one is.
#[derive(Debug, Default)]
pub(crate) struct Grab3D {
    /// The entity carrying the mouse joint.
    joint: Option<Entity>,
}

impl Grab3D {
    /// One frame of it over the 3D view's `scene`, seen through `screen`:
    /// a primary drag that starts on a dynamic body while `playing` grabs
    /// it, the pointer moves the target, and letting go releases it.
    /// Returns whether it has the pointer, so the box and the click leave
    /// the drag alone. `consumed`: whether the gizmo took the press first.
    pub(crate) fn update(
        &mut self,
        scene: &Response,
        frame: &mut UiFrame<'_>,
        screen: Option<&Screen3D>,
        consumed: bool,
        playing: bool,
    ) -> bool {
        let local = |p: Pos2| {
            fanalor_render::glam::Vec2::new(p.x - scene.rect.min.x, p.y - scene.rect.min.y)
        };
        if let Some(joint) = self.joint {
            let held =
                playing && scene.dragged_by(PointerButton::Primary) && holds(frame.world, joint);
            if !held {
                self.release(frame.world);
                return false;
            }
            let ray = screen
                .zip(scene.interact_pointer_pos())
                .and_then(|(screen, p)| Some((screen.ray(local(p))?, -screen.view.forward)));
            if let Some((ray, facing)) = ray {
                follow(frame.world, joint, ray, facing);
            }
            return true;
        }
        if consumed || !playing || !scene.drag_started_by(PointerButton::Primary) {
            return false;
        }
        // From where the press was, not where the drag threshold was crossed.
        let Some(pressed) = scene
            .ctx
            .input(|i| i.pointer.press_origin())
            .or(scene.interact_pointer_pos())
        else {
            return false;
        };
        let Some(ray) = screen.and_then(|screen| screen.ray(local(pressed))) else {
            return false;
        };
        let physics = frame.physics_3d();
        self.joint = grab(frame.world, physics, ray);
        self.joint.is_some()
    }

    /// Lets go of the body, if one is held: the joint's entity despawned.
    pub(crate) fn release(&mut self, world: &mut World) {
        if let Some(joint) = self.joint.take() {
            if world.is_alive(joint) {
                world.despawn(joint);
            }
        }
    }

    /// Whether a body is held.
    #[cfg(test)]
    pub(crate) fn is_holding(&self) -> bool {
        self.joint.is_some()
    }
}

/// Whether the joint is still there and so is the body it pulls: a game may
/// despawn either, and a joint may break.
fn holds(world: &World, joint: Entity) -> bool {
    world
        .get::<Joint3D>(joint)
        .and_then(|joint| joint.a)
        .is_some_and(|id| entity_with_id(world, id).is_some())
}

/// Puts a mouse joint on the dynamic body `ray` meets first, held where it
/// meets it; the entity carrying it, or `None` with nothing there to pull.
fn grab(world: &mut World, physics: &PhysicsWorld3D, ray: Ray3D) -> Option<Entity> {
    let hit = query3d::ray(
        world,
        physics,
        ray.origin,
        ray.direction,
        REACH,
        QueryFilter::new(),
    )?;
    let id = *world.get::<SceneId>(hit.body)?;
    let mass = query3d::mass(world, physics, hit.body)?;
    // A body is a root of the hierarchy: its transform is its place.
    let placed = world.get::<Transform3D>(hit.body)?;
    let on_body = Joint3D::anchor_on(placed, hit.point);
    let joint = world.spawn();
    world.insert(
        joint,
        Joint3D {
            a: Some(id),
            anchor_a: on_body,
            anchor_b: hit.point,
            kind: JointKind3D::Mouse {
                max_force: FORCE_PER_KILOGRAM * mass,
                hertz: HERTZ,
                damping_ratio: DAMPING_RATIO,
            },
            ..Joint3D::default()
        },
    );
    Some(joint)
}

/// Moves the joint's target to where `ray` crosses the plane through it
/// whose normal is `facing` (the view's backward); left where it is when
/// the ray runs along the plane or away from it.
fn follow(world: &mut World, joint: Entity, ray: Ray3D, facing: Vec3) {
    let Some(joint) = world.get_mut::<Joint3D>(joint) else {
        return;
    };
    let target = joint.anchor_b;
    let across = ray.direction.dot(facing);
    if across.abs() < 1e-4 {
        return;
    }
    let t = (target - ray.origin).dot(facing) / across;
    let point = ray.at(t);
    if t > 0.0 && point.is_finite() {
        joint.anchor_b = point;
    }
}

#[cfg(test)]
mod tests;
