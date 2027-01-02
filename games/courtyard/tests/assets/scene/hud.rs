//! The HUD: the minimap and its camera, the gem count, the controls, the
//! options' button.

use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::{
    Align, Camera3D, CameraClear, CameraTarget, Projection3D, Sprite2D, Text, Transform3D,
    UiButton, UiRect,
};

use super::{path, Build};
use crate::layout::*;

impl Build<'_> {
    /// A camera high over the yard looking straight down, into the render
    /// texture the HUD's top-right corner shows.
    pub(super) fn minimap(&mut self) {
        let camera = self.entity(
            "Minimap Camera",
            Transform3D::from_translation(Vec3::new(0.0, 40.0, -3.0))
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        );
        let world = &mut self.app.world;
        world.insert(
            camera,
            Camera3D {
                projection: Projection3D::Orthographic {
                    size: 15.5,
                    near: 1.0,
                    far: 60.0,
                },
                priority: -1,
                clear: CameraClear::Color([0.05, 0.06, 0.08, 1.0]),
                ..Camera3D::default()
            },
        );
        world.insert(
            camera,
            CameraTarget::new(path("textures/minimap.rendertexture.ron")),
        );
        let map = self.ui(
            "Minimap",
            UiRect::pinned(
                Vec2::new(1.0, 0.0),
                Vec2::new(-16.0, 16.0),
                Vec2::splat(200.0),
            ),
        );
        self.app.world.insert(
            map,
            Sprite2D {
                texture: Some(path("textures/minimap.rendertexture.ron")),
                ..Sprite2D::default()
            },
        );
    }

    /// The gem count top-left, the controls bottom-left: the keys' line,
    /// which the game swaps for the touch screen's, under the gem count, at
    /// the first finger.
    pub(super) fn hud(&mut self) {
        let gems = self.ui(
            courtyard::hud::GEMS,
            UiRect::pinned(Vec2::ZERO, Vec2::splat(16.0), Vec2::new(260.0, 34.0)),
        );
        self.app.world.insert(
            gems,
            Text {
                content: courtyard::hud::line(0, GEMS.len() as u32),
                size: 26.0,
                ..Text::default()
            },
        );
        let controls = self.ui(
            courtyard::controls::CONTROLS,
            courtyard::controls::Line::Keys.place(),
        );
        self.app.world.insert(
            controls,
            Text {
                content: courtyard::controls::Line::Keys.text().to_owned(),
                size: 17.0,
                color: [0.85, 0.87, 0.92, 1.0],
                ..Text::default()
            },
        );
    }

    /// The button that opens the options, under the minimap. On a phone held
    /// sideways, 540 points tall, it is 48 CSS pixels, a finger's size, and
    /// ends above the touch screen's tag button, 55 % down.
    pub(super) fn options_button(&mut self) {
        let size = Vec2::new(140.0, 68.0);
        let button = self.ui(
            courtyard::menu::BUTTON,
            UiRect::pinned(Vec2::new(1.0, 0.0), Vec2::new(-16.0, 224.0), size),
        );
        let world = &mut self.app.world;
        world.insert(button, Sprite2D::new([1.0; 4]));
        // Seen through, over the yard.
        world.insert(
            button,
            UiButton {
                normal: [0.03, 0.035, 0.05, 0.55],
                hovered: [0.1, 0.12, 0.17, 0.75],
                pressed: [0.01, 0.012, 0.02, 0.85],
                ..UiButton::default()
            },
        );
        let caption = self.ui(
            "Options Caption",
            UiRect::pinned(Vec2::ZERO, Vec2::new(0.0, 22.0), Vec2::new(size.x, 24.0)),
        );
        self.app.world.insert(
            caption,
            Text {
                content: "Options".to_owned(),
                size: 20.0,
                align: Align::Center,
                ..Text::default()
            },
        );
        self.child(caption, button);
    }
}
