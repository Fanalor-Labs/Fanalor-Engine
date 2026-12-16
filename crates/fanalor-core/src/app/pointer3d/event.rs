//! What a game is told about a pointer and the 3D world.

use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use winit::event::MouseButton;

/// Which pointer: the mouse, or one finger on a touch screen.
///
/// Marked `#[non_exhaustive]`: a pen, or a virtual cursor a pad drives,
/// may come in a patch, so a `match` outside this crate keeps a `_` arm.
/// One naming every variant does not compile (stage 173b):
///
/// ```compile_fail
/// use fanalor_core::PointerId;
///
/// fn every(pointer: PointerId) -> u8 {
///     match pointer {
///         PointerId::Mouse | PointerId::Finger(_) => 0,
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PointerId {
    /// The mouse's cursor.
    Mouse,
    /// A finger, by the platform's id for it — the same
    /// [`Touch::id`](crate::input::Touch::id) while it is down.
    Finger(u64),
}

/// What happened between a pointer and a [`Pickable`].
///
/// A finger is a left button: it enters on touch and exits on lift, and a
/// tap is a left click.
///
/// Marked `#[non_exhaustive]`: drags and the wheel over a pickable may
/// come in a patch, so a `match` outside this crate keeps a `_` arm. One
/// naming every variant does not compile (stage 173b,
/// docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_core::PointerEventKind as K;
///
/// fn every(kind: K) -> u8 {
///     match kind {
///         K::Enter | K::Exit | K::Press(_) | K::Release(_) | K::Click(_) => 0,
///     }
/// }
/// ```
///
/// [`Pickable`]: fanalor_scene::Pickable
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PointerEventKind {
    /// The pointer came over it: the mouse moved onto it, a finger went
    /// down on it or slid onto it.
    Enter,
    /// The pointer left it: moved off it, lifted, went over a control of
    /// the HUD or off the screen — or it was despawned or unmarked, named
    /// once more by this event and never again.
    Exit,
    /// A button went down over it.
    Press(MouseButton),
    /// A button came up over it.
    Release(MouseButton),
    /// A button came up over the one it went down over: after its
    /// [`Release`](Self::Release), in the same frame.
    Click(MouseButton),
}

/// One pointer event on a [`Pickable`] in the 3D world, handed to the tick
/// in [`Tick::pointer_events_3d`](crate::Tick::pointer_events_3d).
///
/// `entity` and `body` are the ray's hit, as
/// [`RayHit3D`](fanalor_physics3d::query3d::RayHit3D) names them: the
/// collider met and what it moves with. The pickable is one of the two —
/// the collider when it is marked, else its body — so a game asking about
/// a marked body reads `body`, one asking about a marked collider reads
/// `entity`. An [`Exit`](PointerEventKind::Exit) repeats where the pointer
/// last met it.
///
/// A frame's output a patch may grow, so `#[non_exhaustive]`: the engine
/// makes it, a game reads it. A literal of it does not compile outside
/// this crate (stage 173b):
///
/// ```compile_fail
/// use fanalor_core::{PointerEvent3D, PointerEventKind, PointerId};
/// use fanalor_render::glam::Vec3;
///
/// let entity = fanalor_ecs::World::new().spawn();
/// let _ = PointerEvent3D {
///     pointer: PointerId::Mouse,
///     kind: PointerEventKind::Enter,
///     entity,
///     body: entity,
///     point: Vec3::ZERO,
///     normal: Vec3::Z,
///     distance: 0.0,
/// };
/// ```
///
/// [`Pickable`]: fanalor_scene::Pickable
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct PointerEvent3D {
    /// The pointer it came from.
    pub pointer: PointerId,
    /// What happened.
    pub kind: PointerEventKind,
    /// The collider the ray met.
    pub entity: Entity,
    /// What it moves with: its compound's body, or itself when static.
    pub body: Entity,
    /// Where the ray met it, in world space.
    pub point: Vec3,
    /// The surface's normal there, unit length, facing the pointer's
    /// camera.
    pub normal: Vec3,
    /// How far from the ray's start, in metres.
    pub distance: f32,
}

impl PointerEvent3D {
    /// Whether it names `entity`, as the collider met or its body.
    pub fn names(&self, entity: Entity) -> bool {
        self.entity == entity || self.body == entity
    }
}
