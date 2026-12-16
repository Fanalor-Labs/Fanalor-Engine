//! The 3D view's state between frames — its camera and its toggles — and
//! what it asks the core to draw.

use fanalor_core::{EditorView3D, Selection3D};
use fanalor_ecs::World;
use fanalor_render::glam::Vec2;
use fanalor_render::render3d::{Overlay3D, View3D};
use fanalor_scene::lighting3d::Preview3D;

use super::camera::ViewportCamera3D;
use super::grid;
use super::outline::outline;
use crate::gizmo::handle3d::{HandlePivot, HandleSpace};
use crate::gizmo::update3d::Stance3D;

/// The 3D view's state between frames: its camera and its toggles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport3D {
    /// Where the view looks from.
    pub camera: ViewportCamera3D,
    /// Whether the preview sun and sky light a scene with no light or
    /// environment of its own (the toolbar's sun button). On by default,
    /// as Godot's is.
    pub preview: bool,
    /// Whether lit surfaces are tinted by the shadow cascade they read
    /// (View ▸ Cascade debug view).
    pub cascade_tint: bool,
    /// Which way the move and rotate handles point (the toolbar's
    /// Global / Local).
    pub space: HandleSpace,
    /// Where the gizmo stands over a selection (the toolbar's Pivot /
    /// Centre).
    pub pivot: HandlePivot,
}

impl Default for Viewport3D {
    fn default() -> Self {
        Self {
            camera: ViewportCamera3D::default(),
            preview: true,
            cascade_tint: false,
            space: HandleSpace::default(),
            pivot: HandlePivot::default(),
        }
    }
}

impl Viewport3D {
    /// What the frame draws for `world`: this camera, the preview where
    /// the world has no light or environment of its own, the grid (`grid`
    /// with the snap `step`) and the cascade tint — no pick, nothing
    /// outlined, no side world merged.
    pub fn request(&self, world: &World, step: f32, grid: bool) -> EditorView3D {
        EditorView3D {
            placement: self.camera.placement(),
            projection: self.camera.projection(),
            preview: Preview3D::for_world(world, self.preview),
            overlay: Overlay3D {
                grid: grid.then(|| grid::grid_for(&self.camera, step)),
                cascade_tint: self.cascade_tint,
            },
            picks: Vec::new(),
            selection: Selection3D::empty(outline()),
            inset: None,
            merged: Vec::new(),
        }
    }

    /// How the gizmo stands with `tool` active: this view's switches.
    pub fn stance(&self, tool: crate::tool::Tool) -> Stance3D {
        Stance3D {
            tool,
            space: self.space,
            pivot: self.pivot,
        }
    }

    /// The camera's view of a picture `size` points across.
    pub fn view(&self, size: Vec2) -> View3D {
        let aspect = size.x.max(1.0) / size.y.max(1.0);
        self.camera
            .projection()
            .view(self.camera.placement(), aspect)
    }
}

#[cfg(test)]
mod tests;
