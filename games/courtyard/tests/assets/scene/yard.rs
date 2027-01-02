//! The yard itself: the sun, the level, the fountain's sound, the ring the
//! tag is aimed with.

use fanalor_render::glam::{EulerRot, Quat, Vec3};
use fanalor_scene::{AudioSource, Decal3D, DirectionalLight3D, Shadows3D, Transform3D};

use super::{path, v, Build};
use crate::layout::*;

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

    /// The level's model: it collides by its own node names (`level.rs`),
    /// so no collider of the level is placed here.
    pub(super) fn level(&mut self) {
        self.model("models/level.glb", "Level", Transform3D::default());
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

    /// The ring where the player's tag would land: the game lays it
    /// (`courtyard::aim`), and until it does it does not show. Over the
    /// footprints, and on no player.
    pub(super) fn aim_ring(&mut self) {
        let ring = self.entity(
            courtyard::aim::RING,
            Transform3D::from_translation(v(START).with_y(0.0)),
        );
        self.app.world.insert(
            ring,
            Decal3D {
                opacity: 0.0,
                layers: courtyard::layers::SCENERY,
                order: 1,
                ..Decal3D::ring(courtyard::aim::ON_THE_GROUND, courtyard::aim::WIDTH)
            },
        );
    }
}
