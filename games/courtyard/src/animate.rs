//! The player as it is seen: its model turned to where it walks, and its
//! animator told how fast, so the blend tree mixes idle, walk and run.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec2};
use fanalor_scene::hierarchy::{children_of, descendants};
use fanalor_scene::{Animator, Name, Transform3D};

/// The player's child drawing it: turned here, since a character's capsule
/// does not turn (`CharacterBody3D`).
pub const MODEL: &str = "Model";

/// The animator parameter the blend tree reads: metres a second over the
/// ground (`animations/character.animator.ron`).
pub const SPEED: &str = "speed";

/// The speed the character's `Walk` clip is drawn at, metres a second: its
/// threshold in the blend tree (`animations/character.animator.ron`), and
/// the player's walk speed unless a scene says otherwise.
pub const WALK_SPEED: f32 = 2.0;

/// The speed the `Run` clip is drawn at, metres a second: its threshold in
/// the blend tree, and the player's run speed unless a scene says
/// otherwise.
pub const RUN_SPEED: f32 = 5.0;

/// How long `Walk` lasts, seconds: one stride, a footfall event each half
/// (`models/character.gltf.import.ron`).
pub const WALK_SECONDS: f32 = 1.0;

/// How long `Run` lasts, seconds: one stride, a footfall event each half.
pub const RUN_SECONDS: f32 = 0.6;

/// Below this, in metres a second, the player stands still: its model
/// keeps the way it last faced.
const STILL: f32 = 0.05;

/// How fast the model turns to face where it walks: the share of the turn
/// left closed per second, as an exponential rate.
const TURN_RATE: f32 = 12.0;

/// Shows `player` moving at `velocity` (world `x`, `z`, metres a second)
/// for a frame of `delta` seconds: its [`MODEL`] child turns towards it,
/// and the first animator under the player is told its [`SPEED`].
pub fn show(world: &mut World, player: Entity, velocity: Vec2, delta: f32) {
    let speed = velocity.length();
    if let Some(model) = model_of(world, player) {
        if speed > STILL && velocity.is_finite() {
            let facing = Quat::from_rotation_y((-velocity.x).atan2(-velocity.y));
            if let Some(transform) = world.get_mut::<Transform3D>(model) {
                let share = 1.0 - (-TURN_RATE * delta.max(0.0)).exp();
                transform.rotation = transform.rotation.slerp(facing, share).normalize();
            }
        }
    }
    let animator = descendants(world, player)
        .into_iter()
        .find(|&entity| world.get::<Animator>(entity).is_some());
    if let Some(animator) = animator.and_then(|entity| world.get_mut::<Animator>(entity)) {
        animator.set_float(SPEED, speed);
    }
}

/// The child of `player` named [`MODEL`].
pub(crate) fn model_of(world: &World, player: Entity) -> Option<Entity> {
    children_of(world, player).into_iter().find(|&child| {
        world
            .get::<Name>(child)
            .is_some_and(|n| n.as_str() == MODEL)
    })
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Vec3;
    use fanalor_scene::animator::ParamValue;
    use fanalor_scene::hierarchy::{resolve_parents, set_parent};
    use fanalor_scene::SceneId;

    use super::*;

    fn player_with_model() -> (World, Entity, Entity, Entity) {
        let mut world = World::new();
        let player = world.spawn();
        world.insert(player, SceneId::new());
        world.insert(player, Transform3D::default());
        let model = world.spawn();
        world.insert(model, SceneId::new());
        world.insert(model, Name::new(MODEL));
        world.insert(model, Transform3D::default());
        set_parent(&mut world, model, player).expect("a plain reparent");
        let rig = world.spawn();
        world.insert(rig, SceneId::new());
        world.insert(rig, Animator::default());
        set_parent(&mut world, rig, model).expect("a plain reparent");
        resolve_parents(&mut world);
        (world, player, model, rig)
    }

    fn facing(world: &World, model: Entity) -> Vec3 {
        world.get::<Transform3D>(model).expect("placed").rotation * Vec3::NEG_Z
    }

    #[test]
    fn the_model_turns_to_where_the_player_walks_and_the_animator_hears_the_speed() {
        let (mut world, player, model, rig) = player_with_model();
        // Walking along +X for a second of frames: the model faces +X.
        for _ in 0..60 {
            show(&mut world, player, Vec2::new(2.0, 0.0), 1.0 / 60.0);
        }
        assert!(
            facing(&world, model).distance(Vec3::X) < 1e-3,
            "{}",
            facing(&world, model)
        );
        let animator = world.get::<Animator>(rig).expect("an animator");
        assert_eq!(animator.parameter(SPEED), Some(ParamValue::Float(2.0)));

        // Stopping keeps the facing and tells the animator zero.
        show(&mut world, player, Vec2::ZERO, 1.0 / 60.0);
        assert!(facing(&world, model).distance(Vec3::X) < 1e-3);
        assert_eq!(
            world.get::<Animator>(rig).expect("kept").parameter(SPEED),
            Some(ParamValue::Float(0.0))
        );
    }

    /// The shipped animator's blend tree and the character's clips are
    /// drawn at the speeds and lengths the constants say.
    #[test]
    fn the_blend_tree_and_the_clips_are_what_the_constants_say() {
        use fanalor_assets::AssetPath;
        use fanalor_scene::animator::BlendTree;
        use fanalor_scene::animator::StateMachines;
        use fanalor_scene::keyframes::AnimationClips;

        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let path = |text: &str| AssetPath::new(text).expect("a valid path");
        let mut machines = StateMachines::new(&root);
        let machine = machines.load(&path("animations/character.animator.ron"));
        let tree = machines
            .get(machine)
            .start_state()
            .and_then(|state| state.tree.clone())
            .expect("the start state plays a tree");
        let BlendTree::Blend1D {
            parameter,
            children,
        } = tree
        else {
            panic!("a 1D tree: {tree:?}");
        };
        assert_eq!(parameter, SPEED);
        let mut clips = AnimationClips::new(&root);
        let mut seen = Vec::new();
        for child in children {
            let clip = clips.load(&child.clip);
            let name = child.clip.as_str().rsplit('/').next().unwrap_or_default();
            seen.push((name.to_owned(), child.threshold, clips.get(clip).duration()));
        }
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        let find = |name: &str| {
            seen.iter()
                .find(|(n, _, _)| n == name)
                .unwrap_or_else(|| panic!("{name} in {seen:?}"))
        };
        let (_, walk_at, walk_for) = find("Walk");
        let (_, run_at, run_for) = find("Run");
        assert!(
            near(*walk_at, WALK_SPEED) && near(*walk_for, WALK_SECONDS),
            "{seen:?}"
        );
        assert!(
            near(*run_at, RUN_SPEED) && near(*run_for, RUN_SECONDS),
            "{seen:?}"
        );
    }

    #[test]
    fn a_player_with_no_model_or_animator_is_left_alone() {
        let mut world = World::new();
        let player = world.spawn();
        world.insert(player, Transform3D::default());
        show(&mut world, player, Vec2::new(f32::NAN, 1.0), 1.0 / 60.0);
        assert_eq!(
            world.get::<Transform3D>(player),
            Some(&Transform3D::default())
        );
    }
}
