//! The door's panel: a UI panel on the north wall beside the doorway, its
//! Open and Close buttons pressed through the pointer's ray (stage 179b).

use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;
use fanalor_scene::{Sprite2D, Text, Transform3D, UiButton, UiPanel3D, UiRect};

use super::{v, Build};
use crate::layout::*;

/// The panel's points a metre: 0.6 × 0.4 m is 240 × 160 points.
const PIXELS_PER_METRE: f32 = 400.0;

impl Build<'_> {
    /// The panel flat on the wall facing the yard — a quad faces its +Z —
    /// its back filling it, a title and the two
    /// buttons on it, each with its label.
    pub(super) fn door_panel(&mut self) {
        let [w, h] = DOOR_PANEL_SIZE;
        let panel = self.entity(
            courtyard::door::PANEL,
            Transform3D::from_translation(v(DOOR_PANEL)),
        );
        let face = UiPanel3D::new(Vec2::new(w, h)).with_pixels_per_metre(PIXELS_PER_METRE);
        let points = Vec2::new(w, h) * PIXELS_PER_METRE;
        self.app.world.insert(panel, face);
        let back = self.rect("Door Panel Back", panel, Vec2::ZERO, points);
        self.app
            .world
            .insert(back, Sprite2D::new([0.12, 0.13, 0.16, 1.0]));
        let title = self.rect(
            "Door Panel Title",
            back,
            Vec2::new(16.0, 12.0),
            Vec2::new(points.x - 32.0, 36.0),
        );
        self.app.world.insert(title, label("Door", 28.0));
        let size = Vec2::new((points.x - 44.0) / 2.0, 72.0);
        for (name, text, x) in [
            (courtyard::door::OPEN, "Open", 16.0),
            (courtyard::door::CLOSE, "Close", 28.0 + size.x),
        ] {
            let button = self.rect(name, back, Vec2::new(x, 64.0), size);
            let world = &mut self.app.world;
            world.insert(button, Sprite2D::new([1.0; 4]));
            world.insert(button, UiButton::default());
            let caption = self.rect(
                &format!("{name} Label"),
                button,
                Vec2::new(14.0, 20.0),
                Vec2::new(size.x - 28.0, 32.0),
            );
            self.app.world.insert(caption, label(text, 26.0));
        }
    }

    /// A named rect under `parent`, pinned at `at` from its top-left.
    fn rect(&mut self, name: &str, parent: Entity, at: Vec2, size: Vec2) -> Entity {
        let rect = self.ui(name, UiRect::pinned(Vec2::ZERO, at, size));
        self.child(rect, parent);
        rect
    }
}

fn label(content: &str, size: f32) -> Text {
    Text {
        content: content.to_owned(),
        size,
        color: [0.92, 0.93, 0.96, 1.0],
        ..Text::default()
    }
}
