//! The player — its capsule, its model and its feet — cut out of the
//! scene as the prefab every peer's player is spawned from, and the
//! camera that follows whichever is this run's.

use courtyard::footsteps::FEET;
use courtyard::Player;
use fanalor_ecs::Entity;
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::animator::Animator;
use fanalor_scene::Ambient3D;
use fanalor_scene::{
    AudioListener, AudioSource, Background3D, Camera3D, CameraFollow3D, CharacterBody3D,
    Collider3D, ColliderShape3D, Environment3D, FollowMode3D, LagCompensated, LookActions,
    Replicated, Transform3D,
};

use super::{path, v, Build, ANIMATOR, CHARACTER};
use crate::layout::*;

impl Build<'_> {
    /// The player: a capsule character, its model (the skinned character,
    /// playing its blend tree) and its feet. Replicated — its transform
    /// and its [`Player`] — ahead of the crates, and remembered tick by
    /// tick on the server so a tag is tested where its shooter saw it.
    pub(super) fn player(&mut self) -> Entity {
        let player = self.entity("Player", Transform3D::from_translation(v(START)));
        let world = &mut self.app.world;
        world.insert(player, Player::default());
        world.insert(player, Replicated::with_priority(4.0));
        world.insert(player, LagCompensated);
        world.insert(
            player,
            CharacterBody3D {
                push_force: 400.0,
                ..CharacterBody3D::default()
            },
        );
        world.insert(
            player,
            Collider3D::new(ColliderShape3D::Capsule {
                half_height: START[1],
                radius: 0.3,
            }),
        );
        // The model stands on the capsule's foot; the game turns it.
        let model = self.entity(
            courtyard::animate::MODEL,
            Transform3D::from_translation(Vec3::new(0.0, -START[1], 0.0)),
        );
        self.child(model, player);
        // The character faces +Z as glTF draws it; turned to face −Z
        // within the model, as cameras and lights do, so the game turns the
        // model by the world's convention.
        let figure = self.model(
            CHARACTER,
            "Character",
            Transform3D::default().with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
        );
        self.app.world.insert(figure, Animator::new(path(ANIMATOR)));
        self.keep(figure);
        self.child(figure, model);
        let feet = self.entity(
            FEET,
            Transform3D::from_translation(Vec3::new(0.0, -START[1], 0.0)),
        );
        self.app.world.insert(
            feet,
            AudioSource {
                clip: Some(path("sounds/footstep.wav")),
                volume: 0.6,
                range: 15.0,
                play_on_spawn: false,
                bus: "sfx".to_owned(),
                ..AudioSource::default()
            },
        );
        self.child(feet, player);
        player
    }

    /// The third-person camera on its arm, turned by the look actions; the
    /// ears, and the sky. It follows nothing in the file: the game points
    /// it at this run's own player once there is one (`follow.rs`).
    pub(super) fn camera(&mut self) {
        let pivot = v(START) + Vec3::new(0.0, 0.6, 0.0);
        let tilt = Quat::from_rotation_x(-0.25);
        let distance = 4.5;
        let camera = self.entity(
            "Camera",
            Transform3D::from_translation(pivot + tilt * Vec3::Z * distance).with_rotation(tilt),
        );
        let world = &mut self.app.world;
        world.insert(camera, Camera3D::default());
        world.insert(
            camera,
            CameraFollow3D {
                target: None,
                mode: FollowMode3D::ThirdPerson {
                    distance,
                    arm_radius: 0.25,
                },
                offset: Vec3::new(0.0, 0.6, 0.0),
                pitch_limits: Vec2::new(-1.1, 0.5),
                look: Some(LookActions {
                    left: "look_left".to_owned(),
                    right: "look_right".to_owned(),
                    down: "look_down".to_owned(),
                    up: "look_up".to_owned(),
                }),
                look_speed: 2.5,
                ..CameraFollow3D::default()
            },
        );
        world.insert(camera, AudioListener::default());
        world.insert(
            camera,
            Environment3D {
                ambient: Ambient3D::FromSky,
                background: Background3D::Panorama {
                    path: path("skies/courtyard.hdr"),
                },
                ..Environment3D::default()
            },
        );
    }
}
