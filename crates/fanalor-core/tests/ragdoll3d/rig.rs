//! What the ragdoll tests share: the courtyard character on a floor, its
//! test-made ragdoll of 11 bones, and readings of the parts.

use std::path::PathBuf;

use fanalor_assets::AssetPath;
use fanalor_core::App;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::hierarchy::{drawn_matrix_3d, set_parent};
use fanalor_scene::joint::AngleLimit;
use fanalor_scene::keyframes::target::resolve;
use fanalor_scene::prefab::{refresh_overrides, Prefabs};
use fanalor_scene::{
    AnimationPlayer, AudioListener, Collider3D, ColliderShape3D, ComponentRegistry, Joint3D,
    JointKind3D, LookAt3D, Name, Ragdoll3D, RagdollBone3D, RagdollLink3D, RagdollPart3D, SceneId,
    Transform3D, TwoBoneIk3D,
};

/// The fixed step, and the frame most tests draw at.
pub const STEP: f32 = 1.0 / 60.0;

/// The courtyard character's clips.
pub const IDLE: &str = "models/character.gltf#Animation/Idle";
pub const RUN: &str = "models/character.gltf#Animation/Run";

/// The courtyard sample's assets.
pub fn assets() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../games/courtyard/assets")
}

/// An app on the courtyard's assets, with gravity, a floor whose top is
/// y = 0, and 3D ears: the run's footsteps are heard placed, not warned
/// about — the log is one for every test in this binary, and 4d reads it.
pub fn app() -> App {
    let mut app = App::default().with_asset_root(assets());
    app.gravity_3d = Vec3::new(0.0, -9.81, 0.0);
    floor(&mut app.world);
    let ears = app.world.spawn();
    app.world.insert(ears, SceneId::new());
    app.world.insert(ears, Name::new("Ears"));
    app.world.insert(ears, Transform3D::default());
    app.world.insert(ears, AudioListener::default());
    app
}

/// A 40 m square floor whose top is y = 0.
pub fn floor(world: &mut World) -> Entity {
    let floor = world.spawn();
    world.insert(floor, SceneId::new());
    world.insert(floor, Name::new("Floor"));
    world.insert(
        floor,
        Transform3D::from_translation(Vec3::new(0.0, -0.5, 0.0)),
    );
    world.insert(floor, Collider3D::cuboid(Vec3::new(20.0, 0.5, 20.0)));
    floor
}

/// Spawns the courtyard character at `at` playing `clip`, its ragdoll on
/// the model's root, not yet active. Answers the model's root.
pub fn character(app: &mut App, at: Transform3D, clip: &str) -> Entity {
    let model = AssetPath::new("models/character.gltf").expect("a valid path");
    let instance = app.spawn(&model, at).expect("the character spawns");
    let top = instance.root().expect("one root");
    let player = app
        .world
        .get_mut::<AnimationPlayer>(top)
        .expect("the model's own player");
    player.clip = Some(AssetPath::new(clip).expect("a valid path"));
    player.playing = true;
    app.world.insert(top, ragdoll());
    // Recorded as the instance's own, as the editor's inspector records
    // an edit, so the instance kept in step with its model keeps them.
    let mut prefabs = Prefabs::new(assets());
    let registry = ComponentRegistry::with_defaults();
    refresh_overrides(&mut app.world, &registry, &mut prefabs, top).expect("compared");
    top
}

fn capsule(path: &str, length: f32, radius: f32, mass: f32, link: RagdollLink3D) -> RagdollBone3D {
    RagdollBone3D {
        joint: path.to_owned(),
        shape: ColliderShape3D::Capsule {
            half_height: length / 2.0,
            radius,
        },
        offset: Vec3::new(0.0, -length / 2.0, 0.0),
        mass,
        link,
        ..RagdollBone3D::default()
    }
}

fn ball(axis: Vec3, cone: f32, twist: f32) -> RagdollLink3D {
    RagdollLink3D::Ball {
        axis,
        cone_limit: Some(cone.to_radians()),
        twist_limit: Some(AngleLimit {
            lower: -twist.to_radians(),
            upper: twist.to_radians(),
        }),
    }
}

fn hinge(lower: f32, upper: f32) -> RagdollLink3D {
    RagdollLink3D::Hinge {
        axis: Vec3::X,
        limit: Some(AngleLimit {
            lower: lower.to_radians(),
            upper: upper.to_radians(),
        }),
    }
}

/// The character's ragdoll: a pelvis, a chest and a head; arms and legs
/// of two capsules each. The character faces +Z, so an elbow bends its
/// hand forward (−X turn) and a knee its foot back (+X turn).
pub fn ragdoll() -> Ragdoll3D {
    const HIPS: &str = "Import/Hips";
    const SPINE: &str = "Import/Hips/Spine";
    let shoulder = ball(Vec3::NEG_Y, 80.0, 40.0);
    let hip = ball(Vec3::NEG_Y, 60.0, 20.0);
    let elbow = hinge(-140.0, 0.0);
    let knee = hinge(0.0, 140.0);
    let mut bones = vec![
        RagdollBone3D {
            joint: HIPS.to_owned(),
            shape: ColliderShape3D::Box {
                half_extents: Vec3::new(0.15, 0.08, 0.1),
            },
            mass: 12.0,
            ..RagdollBone3D::default()
        },
        RagdollBone3D {
            joint: SPINE.to_owned(),
            shape: ColliderShape3D::Box {
                half_extents: Vec3::new(0.16, 0.2, 0.1),
            },
            offset: Vec3::new(0.0, 0.2, 0.0),
            mass: 20.0,
            link: ball(Vec3::Y, 30.0, 20.0),
            ..RagdollBone3D::default()
        },
        RagdollBone3D {
            joint: format!("{SPINE}/Head"),
            shape: ColliderShape3D::Sphere { radius: 0.11 },
            offset: Vec3::new(0.0, 0.12, 0.0),
            mass: 5.0,
            link: ball(Vec3::Y, 40.0, 45.0),
            ..RagdollBone3D::default()
        },
    ];
    for side in ["L", "R"] {
        let arm = format!("{SPINE}/UpperArm{side}");
        bones.push(capsule(&arm, 0.28, 0.05, 2.5, shoulder));
        bones.push(capsule(
            &format!("{arm}/Forearm{side}"),
            0.28,
            0.045,
            1.5,
            elbow,
        ));
        let thigh = format!("{HIPS}/Thigh{side}");
        bones.push(capsule(&thigh, 0.42, 0.07, 8.0, hip));
        bones.push(capsule(
            &format!("{thigh}/Shin{side}"),
            0.48,
            0.06,
            4.0,
            knee,
        ));
    }
    Ragdoll3D {
        bones,
        ..Ragdoll3D::default()
    }
}

/// Switches `owner`'s ragdoll on or off.
pub fn set_active(world: &mut World, owner: Entity, active: bool) {
    world.get_mut::<Ragdoll3D>(owner).expect("a ragdoll").active = active;
}

/// `owner`'s parts, each with its mark.
pub fn parts(world: &World, owner: Entity) -> Vec<(Entity, RagdollPart3D)> {
    world
        .query::<RagdollPart3D>()
        .filter(|(_, part)| part.owner == owner)
        .map(|(entity, part)| (entity, *part))
        .collect()
}

/// The joint at `path` under `owner`.
pub fn joint(world: &World, owner: Entity, path: &str) -> Entity {
    resolve(world, owner, path).unwrap_or_else(|| panic!("{path} under the model"))
}

/// Where `entity` is drawn, in the world.
pub fn drawn(world: &World, entity: Entity) -> Transform3D {
    Transform3D::from_matrix(drawn_matrix_3d(world, entity))
}

/// The lowest point of `entity`'s collider as its transform places it.
pub fn lowest(world: &World, entity: Entity) -> f32 {
    let t = world.get::<Transform3D>(entity).expect("placed");
    let collider = world.get::<Collider3D>(entity).expect("a shape");
    let centre = t.translation + t.rotation * collider.offset;
    match collider.shape {
        ColliderShape3D::Sphere { radius } => centre.y - radius,
        ColliderShape3D::Capsule {
            half_height,
            radius,
        } => {
            let along = (t.rotation * Vec3::Y * (half_height - radius)).y.abs();
            centre.y - along - radius
        }
        ColliderShape3D::Box { half_extents } => {
            let mut low = f32::MAX;
            for corner in 0..8 {
                let sign = |bit: u32| if corner & (1 << bit) == 0 { -1.0 } else { 1.0 };
                let local = half_extents * Vec3::new(sign(0), sign(1), sign(2));
                low = low.min((centre + t.rotation * local).y);
            }
            low
        }
        ref other => panic!("no {} in this ragdoll", other.kind()),
    }
}

/// How far past its limits, in degrees, the joint on `part` stands — 0
/// within them.
pub fn past_limits(world: &World, part: Entity) -> f32 {
    let joint = world.get::<Joint3D>(part).expect("a linked part");
    let other = world
        .query::<SceneId>()
        .find(|(_, id)| Some(**id) == joint.b)
        .map(|(entity, _)| entity)
        .expect("the parent part");
    let q_a = world.get::<Transform3D>(part).expect("placed").rotation;
    let q_b = world.get::<Transform3D>(other).expect("placed").rotation;
    let r = (q_b.inverse() * q_a * joint.reference.inverse()).normalize();
    let beyond =
        |angle: f32, limit: &AngleLimit| (limit.lower - angle).max(angle - limit.upper).max(0.0);
    let degrees = match joint.kind {
        JointKind3D::Ball {
            axis,
            cone_limit,
            twist_limit,
        } => {
            let swing = (q_a * (joint.reference.inverse() * axis)).angle_between(q_b * axis);
            let cone = cone_limit.map_or(0.0, |limit| (swing - limit).max(0.0));
            let twist = twist_limit.map_or(0.0, |limit| beyond(twist(r, axis), &limit));
            cone.max(twist)
        }
        JointKind3D::Hinge { axis, limit, .. } => {
            limit.map_or(0.0, |limit| beyond(twist(r, axis), &limit))
        }
        _ => 0.0,
    };
    degrees.to_degrees()
}

/// `r`'s turn about the unit `axis`, in radians within (−π, π].
fn twist(r: Quat, axis: Vec3) -> f32 {
    let along = Vec3::new(r.x, r.y, r.z).dot(axis);
    let angle = 2.0 * along.atan2(r.w);
    if angle > std::f32::consts::PI {
        angle - std::f32::consts::TAU
    } else if angle <= -std::f32::consts::PI {
        angle + std::f32::consts::TAU
    } else {
        angle
    }
}

/// The angle between two rotations, in radians — read from the half-angle's
/// sine, which `Quat::angle_between`'s cosine cannot resolve below a few
/// 1e-4 rad in `f32`.
pub fn turn_between(a: Quat, b: Quat) -> f32 {
    let d = a.inverse() * b;
    2.0 * Vec3::new(d.x, d.y, d.z).length().atan2(d.w.abs())
}

/// A `Goal` under the model's root, with the left leg reaching for it and
/// the head looking at it: what a ragdolled joint must ignore.
pub fn reach_for_a_goal(world: &mut World, owner: Entity) {
    let goal = world.spawn();
    world.insert(goal, SceneId::new());
    world.insert(goal, Name::new("Goal"));
    world.insert(
        goal,
        Transform3D::from_translation(Vec3::new(0.1, 0.3, 0.3)),
    );
    set_parent(world, goal, owner).expect("a plain reparent");
    let foot = joint(world, owner, "Import/Hips/ThighL/ShinL/FootL");
    world.insert(
        foot,
        TwoBoneIk3D {
            target: "Goal".to_owned(),
            root: 5,
            ..TwoBoneIk3D::default()
        },
    );
    let head = joint(world, owner, "Import/Hips/Spine/Head");
    world.insert(
        head,
        LookAt3D {
            target: "Goal".to_owned(),
            root: 4,
            forward: Vec3::Z,
            ..LookAt3D::default()
        },
    );
}
