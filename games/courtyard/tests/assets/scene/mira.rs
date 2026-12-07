//! Mira: the NPC by the fountain, a billboard with a name tag.

use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{
    Align, Billboard3D, Collider3D, ColliderShape3D, Sprite2D, Sprite3D, Text, Transform3D,
    UiFollow, UiRect,
};

use super::{path, v, Build};
use crate::layout::*;

impl Build<'_> {
    /// Mira: a billboard turned about up to the camera, a capsule the
    /// player bumps into, and a name tag over her head on the HUD.
    pub(super) fn mira(&mut self) {
        let pixel = 0.075;
        let half = 24.0 * pixel / 2.0;
        let mira = self.entity(
            "Mira",
            Transform3D::from_translation(v(MIRA) + Vec3::new(0.0, half, 0.0)),
        );
        let world = &mut self.app.world;
        world.insert(
            mira,
            Sprite3D {
                texture: Some(path("sprites/mira.png")),
                pixel_size: pixel,
                billboard: Billboard3D::YAxis,
                ..Sprite3D::default()
            },
        );
        world.insert(
            mira,
            Collider3D::new(ColliderShape3D::Capsule {
                half_height: half,
                radius: 0.35,
            }),
        );
        let head = self.entity(
            "Mira Head",
            Transform3D::from_translation(Vec3::new(0.0, half + 0.15, 0.0)),
        );
        self.child(head, mira);
        let target = self.id(head);
        let tag = self.ui(
            "Mira Tag",
            UiRect::pinned(Vec2::ZERO, Vec2::new(-44.0, -26.0), Vec2::new(88.0, 26.0)),
        );
        let world = &mut self.app.world;
        world.insert(
            tag,
            UiFollow {
                target: Some(target),
                offset: Vec2::ZERO,
                hide_offscreen: true,
            },
        );
        world.insert(
            tag,
            Sprite2D {
                color: [0.05, 0.04, 0.08, 0.7],
                ..Sprite2D::default()
            },
        );
        let label = self.ui("Mira Name", UiRect::stretched(0.0));
        self.app.world.insert(
            label,
            Text {
                content: "Mira".to_owned(),
                size: 18.0,
                align: Align::Center,
                color: [1.0, 0.92, 0.6, 1.0],
                sort_order: 1,
                ..Text::default()
            },
        );
        self.child(label, tag);
    }
}
