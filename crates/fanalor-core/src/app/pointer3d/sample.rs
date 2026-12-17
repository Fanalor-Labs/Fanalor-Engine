//! A frame's pointer as the 3D world sees it: the ray under it, through
//! the camera drawn there, and its buttons' edges.

use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_scene::camera::{screen_shots, AnyShot};
use fanalor_scene::camera3d::Ray3D;
use fanalor_scene::{hierarchy, Camera3D};
use winit::event::MouseButton;

use super::event::PointerId;

/// One pointer this frame: read before the UI's controls update, so a
/// world-space panel is given its ray before they do (stage 179b).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sample {
    /// Which.
    pub(crate) pointer: PointerId,
    /// The ray under it, through the topmost 3D camera drawn there;
    /// `None` where no 3D camera is drawn under it.
    pub(crate) ray: Option<Ray3D>,
    /// The UI has it — the HUD, as the frame's press found the HUD, or a
    /// panel in the world it met first (stage 179b): it is over nothing in
    /// the world, and a press the UI took is the UI's to its release.
    pub(crate) ui: bool,
    /// The buttons that went down this frame.
    pub(crate) pressed: Vec<MouseButton>,
    /// The buttons that came up this frame.
    pub(crate) released: Vec<MouseButton>,
    /// It is gone after this frame: a finger lifted, or the mouse as the
    /// window lost the focus.
    pub(crate) lifted: bool,
    /// What came up this frame was taken away, not let go of — a finger
    /// cancelled, the focus lost: released, and no click (Bevy's
    /// `Cancel`).
    pub(crate) cancelled: bool,
}

/// The screen's 3D cameras, for the frame's pointers: each with the part
/// of the screen it draws, in pixels, topmost first.
pub(crate) struct Lenses {
    shots: Vec<(Camera3D, fanalor_render::glam::Affine3A, [f32; 4])>,
}

impl Lenses {
    /// `world`'s 3D screen cameras on a `screen` of that many pixels, in
    /// the order a point is looked for under them: the one drawn last —
    /// on top — first. A camera into a render texture is never one: what
    /// it draws is not under the pointer.
    pub(crate) fn new(world: &World, screen: Vec2) -> Self {
        let (width, height) = (screen.x.max(0.0) as u32, screen.y.max(0.0) as u32);
        let mut shots = Vec::new();
        if width > 0 && height > 0 {
            for shot in screen_shots(world).iter().rev() {
                let AnyShot::D3(shot) = shot else {
                    continue;
                };
                let [x, y, w, h] = shot.camera.viewport.pixels(width, height);
                let placement = hierarchy::drawn_matrix_3d(world, shot.entity);
                shots.push((
                    shot.camera,
                    placement,
                    [x as f32, y as f32, w as f32, h as f32],
                ));
            }
        }
        Self { shots }
    }

    /// The ray under `at`, pixels of the screen from its top left: through
    /// the topmost 3D camera whose viewport holds it, placed where the
    /// frame draws it. `None` where no 3D camera draws.
    pub(crate) fn ray(&self, at: Vec2) -> Option<Ray3D> {
        let (camera, placement, [x, y, w, h]) =
            self.shots.iter().find(|(_, _, [x, y, w, h])| {
                (*x..x + w).contains(&at.x) && (*y..y + h).contains(&at.y)
            })?;
        camera.viewport_to_ray(*placement, Vec2::new(*w, *h), at - Vec2::new(*x, *y))
    }
}

impl Sample {
    /// The ray it casts into the world: none while the UI has it.
    pub(crate) fn world_ray(&self) -> Option<Ray3D> {
        self.ray.filter(|_| !self.ui)
    }
}
