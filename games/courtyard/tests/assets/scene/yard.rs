//! The yard itself: the sun, the level and its colliders, the fountain's
//! sound.

use fanalor_render::glam::{EulerRot, Quat, Vec3};
use fanalor_scene::{
    AudioSource, Collider3D, ColliderShape3D, DirectionalLight3D, Shadows3D, Transform3D,
};

use super::{path, v, Build};
use crate::layout::*;
use crate::level::solids;
use crate::tower::flights;

impl Build<'_> {
    pub(super) fn sun(&mut self) {
        let (yaw, pitch) = sun_angles();
        let sun = self.entity(
            "Sun",
            Transform3D::from_translation(Vec3::new(0.0, 12.0, 0.0))
                .with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0)),
        );
        self.app.world.insert(
            sun,
            DirectionalLight3D {
                color: [1.0, 0.95, 0.86],
                energy: 1.8,
                shadows: Some(Shadows3D::default()),
                ..DirectionalLight3D::default()
            },
        );
    }

    /// The level's model, and a static collider for each of its solids and
    /// each of the tower's flights.
    pub(super) fn level(&mut self) {
        self.model("models/level.glb", "Level", Transform3D::default());
        let colliders = self.entity("Colliders", Transform3D::default());
        for (i, (min, max)) in solids().into_iter().enumerate() {
            let (min, max) = (v(min), v(max));
            let solid = self.entity(
                &format!("Solid {i}"),
                Transform3D::from_translation((min + max) / 2.0),
            );
            self.app
                .world
                .insert(solid, Collider3D::cuboid((max - min) / 2.0));
            self.child(solid, colliders);
        }
        for (i, flight) in flights().into_iter().enumerate() {
            let solid = self.entity(
                &format!("Flight {}", i + 1),
                Transform3D::from_translation(v(flight.centre()))
                    .with_rotation(Quat::from_rotation_z(flight.angle())),
            );
            self.app
                .world
                .insert(solid, Collider3D::cuboid(v(flight.half_extents())));
            self.child(solid, colliders);
        }
        let [fx, fz] = FOUNTAIN;
        let basin = self.entity(
            "Basin",
            Transform3D::from_translation(Vec3::new(fx, BASIN[2] / 2.0, fz)),
        );
        self.app.world.insert(
            basin,
            Collider3D::new(ColliderShape3D::Cylinder {
                half_height: BASIN[2] / 2.0,
                radius: BASIN[1],
            }),
        );
        self.child(basin, colliders);
    }

    /// The fountain's sound: a loop heard within 14 m, at 0.2 — under a
    /// footstep, by ear, even with the camera over the water and the feet
    /// its whole arm away (`tests/fountain.rs`); at 0.8 it drowned them.
    pub(super) fn fountain(&mut self) {
        let [fx, fz] = FOUNTAIN;
        let water = self.entity(
            "Fountain",
            Transform3D::from_translation(Vec3::new(fx, 0.6, fz)),
        );
        self.app.world.insert(
            water,
            AudioSource {
                clip: Some(path("sounds/fountain.wav")),
                volume: 0.2,
                looping: true,
                play_on_spawn: true,
                range: 14.0,
                bus: "sfx".to_owned(),
                ..AudioSource::default()
            },
        );
    }
}
