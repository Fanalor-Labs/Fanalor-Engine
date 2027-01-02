//! The player — its capsule and its model — cut out of the
//! scene as the prefab every peer's player is spawned from, and the
//! camera that follows whichever is this run's.

use courtyard::Player;
use fanalor_ecs::Entity;
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::animator::Animator;
use fanalor_scene::hierarchy::descendants;
use fanalor_scene::particles3d::EmitShape3D;
use fanalor_scene::Ambient3D;
use fanalor_scene::{
    AudioListener, Background3D, Camera3D, CameraFollow3D, CharacterBody3D, Collider3D,
    ColliderShape3D, Environment3D, FollowMode3D, Gradient, GradientKey, LagCompensated,
    LookActions, LookAt3D, MeshInstance3D, Name, ParticleEmitter3D, Replicated, Transform3D,
    TwoBoneIk3D,
};

use super::{path, v, Build, ANIMATOR, CHARACTER};
use crate::layout::*;

impl Build<'_> {
    /// The player: a capsule character and its model (the skinned
    /// character, playing its blend tree, whose clips sound its footsteps,
    /// with the ragdoll it falls as when tagged). Replicated — its transform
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
        world.insert(player, courtyard::layers::movers());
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
        self.limbs(model, figure);
        self.ragdoll(figure);
        self.keep(figure);
        // Off the layer the footprints and the tag's ring lie on.
        for part in descendants(&self.app.world, figure) {
            if let Some(mesh) = self.app.world.get_mut::<MeshInstance3D>(part) {
                mesh.light_layers = courtyard::layers::FIGURES;
                self.keep(part);
            }
        }
        self.child(figure, model);
        self.dust(player);
        player
    }

    /// The dust at the player's feet: nothing of itself (`rate` 0), a burst
    /// with each step of a run and at a landing (`courtyard::dust`). Pale
    /// puffs thrown outward over the ground, that swell, slow and are gone
    /// in a second.
    fn dust(&mut self, player: Entity) {
        let feet = Vec3::new(0.0, 0.12 - START[1], 0.0);
        let dust = self.entity(courtyard::dust::DUST, Transform3D::from_translation(feet));
        let pale = |alpha: f32| [0.9, 0.8, 0.62, alpha];
        self.app.world.insert(
            dust,
            ParticleEmitter3D {
                emitting: false,
                rate: 0.0,
                max_particles: 96,
                lifetime: (0.5, 1.0),
                speed: (0.4, 1.3),
                // No way of its own: outward from the feet.
                direction: Vec3::ZERO,
                spread: 0.5,
                acceleration: Vec3::new(0.0, 0.4, 0.0),
                drag: 3.0,
                shape: EmitShape3D::Ring {
                    inner: 0.05,
                    outer: 0.2,
                },
                size: (0.2, 0.7),
                gradient: Some(Gradient::new(vec![
                    GradientKey::new(0.0, pale(0.0)),
                    GradientKey::new(0.1, pale(0.7)),
                    GradientKey::new(0.5, pale(0.35)),
                    GradientKey::new(1.0, pale(0.0)),
                ])),
                rotation: (0.0, std::f32::consts::TAU),
                angular_velocity: (-0.6, 0.6),
                lit: true,
                soft: 0.1,
                ..ParticleEmitter3D::default()
            },
        );
        self.child(dust, player);
    }

    /// The figure's IK (stage 176): a two-bone IK on each foot, its knee
    /// pointed ahead, and a look on its head, limited to 60°. Their
    /// targets hang from `model`, which the game turns: it puts the feet's
    /// on the ground under them (`courtyard::feet`) and the look's on the
    /// nearest player's head (`courtyard::gaze`), and sets every weight
    /// each frame; the file's are 0.
    fn limbs(&mut self, model: Entity, figure: Entity) {
        // The character is turned to face −Z within the model: its left,
        // +X as glTF draws it, is −X here.
        for (foot, x) in courtyard::feet::FEET.into_iter().zip([-0.09, 0.09]) {
            let side = foot.trim_start_matches("Foot");
            let target = format!("FootTarget{side}");
            let pole = format!("KneePole{side}");
            let at = self.entity(
                &target,
                Transform3D::from_translation(Vec3::new(x, 0.0, 0.0)),
            );
            self.child(at, model);
            let ahead = Vec3::new(x, 0.5, -2.0);
            let ahead = self.entity(&pole, Transform3D::from_translation(ahead));
            self.child(ahead, model);
            let tip = self.part(figure, foot);
            self.app.world.insert(
                tip,
                TwoBoneIk3D {
                    target,
                    pole: Some(pole),
                    // Shin, thigh, hips, import, character, model.
                    root: 6,
                    weight: 0.0,
                    ..TwoBoneIk3D::default()
                },
            );
            self.keep(tip);
        }
        let at = Transform3D::from_translation(Vec3::new(0.0, 1.6, -2.0));
        let look = self.entity("LookTarget", at);
        self.child(look, model);
        let head = self.part(figure, courtyard::gaze::HEAD);
        self.app.world.insert(
            head,
            LookAt3D {
                target: "LookTarget".to_owned(),
                // Spine, hips, import, character, model.
                root: 5,
                // The face's way, as glTF draws it.
                forward: Vec3::Z,
                limit_degrees: 60.0,
                weight: 0.0,
                enabled: true,
            },
        );
        self.keep(head);
    }

    /// The figure's ragdoll (stage 177b), made by the editor's Create
    /// ragdoll from its skin — pelvis and chest boxes, a head's sphere, a
    /// capsule down each arm's and leg's two bones — on the level's layer
    /// alone. Off: the game switches it on for a stun (`courtyard::fall`).
    fn ragdoll(&mut self, figure: Entity) {
        let mut ragdoll =
            fanalor_scene::ragdoll3d::create(&self.app.world, figure).expect("the figure's skin");
        ragdoll.layers = courtyard::layers::ragdolls();
        self.app.world.insert(figure, ragdoll);
    }

    /// The part of the model instance `root` called `name`.
    fn part(&self, root: Entity, name: &str) -> Entity {
        let world = &self.app.world;
        descendants(world, root)
            .into_iter()
            .find(|&e| world.get::<Name>(e).is_some_and(|n| n.as_str() == name))
            .unwrap_or_else(|| panic!("the character has a {name}"))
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
