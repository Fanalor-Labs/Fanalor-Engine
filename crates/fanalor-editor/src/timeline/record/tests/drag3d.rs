//! Recording in 3D: a gizmo's move and turn keyed at the playhead as
//! `Transform3D` tracks, the rotation as a quaternion; and a clip read out
//! of a model refusing every edit.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::hierarchy::{resolve_parents, set_parent};
use fanalor_scene::keyframes::Track;
use fanalor_scene::{Name, SceneId, Transform3D};

use super::*;
use crate::euler_hint::EulerHints;
use crate::gizmo::grip3d::{Basis3D, Grip3D};
use crate::gizmo::handle3d::{Axis3, Handle3D, HandlePivot, HandleSpace};
use crate::gizmo::held3d::{Carried3D, Held3D};
use crate::gizmo::screen3d::tests::same_turn;
use crate::selection::Selection;
use crate::tool::Tool;
use crate::undo::shortcut::UndoAction;

/// A player at the origin whose clip turns its `Cube` a quarter about Y
/// over a second; the cube authored a metre along X, unturned.
fn scene() -> (World, AnimationClips, AssetPath, Entity, Entity, Timeline) {
    let mut clips = AnimationClips::new("no-such-root");
    let path = AssetPath::new("turn.anim.ron").expect("valid");
    let handle = clips.load(&path);
    let mut track = Track::new("Cube", Property::Rotation3D);
    track.set_key(0.0, Value::Quat(Quat::IDENTITY));
    track.set_key(1.0, Value::Quat(Quat::from_rotation_y(FRAC_PI_2)));
    clips.get_mut(handle).tracks = vec![track];

    let mut world = World::new();
    let root = world.spawn();
    world.insert(root, SceneId::new());
    world.insert(root, Transform3D::default());
    world.insert(root, AnimationPlayer::new(path.clone()));
    let cube = world.spawn();
    world.insert(cube, SceneId::new());
    world.insert(cube, Name::new("Cube"));
    world.insert(cube, Transform3D::from_translation(Vec3::X));
    set_parent(&mut world, cube, root).expect("a plain reparent");
    resolve_parents(&mut world);

    let mut timeline = Timeline {
        playhead: 0.5,
        preview: true,
        record: true,
        ..Timeline::default()
    };
    timeline.open(&path);
    timeline.settle(&path, clips.get(handle), true);
    (world, clips, path, root, cube, timeline)
}

/// The gizmo's drag of `cube` with `tool` on `handle`, grabbed at
/// `from` and let go at `to`, as the viewport writes it.
fn drag(world: &mut World, cube: Entity, tool: Tool, handle: Handle3D, from: Vec3, to: Vec3) {
    let mut selection = Selection::default();
    selection.add(cube);
    let carried = Carried3D::of(
        world,
        &selection,
        tool,
        HandleSpace::Global,
        HandlePivot::Pivot,
    )
    .expect("a primary");
    let grip = Grip3D {
        tool,
        handle,
        frame: carried.frame,
        space: HandleSpace::Global,
        basis: Basis3D {
            forward: Vec3::NEG_Z,
            right: Vec3::X,
            up: Vec3::Y,
            per_point: 0.01,
        },
        start_scale: carried.primary.scale,
    };
    let mut hints = EulerHints::default();
    let mut held = Held3D::new(
        crate::gizmo::drag3d::Drag3D::begin_at(grip, from),
        carried.primary_entity,
        carried.entities,
        world,
        &mut hints,
    );
    let change = held.drag.change_at(to, None);
    assert!(held.apply(world, change, &mut hints));
}

/// One editor frame around `edit`, as the editor runs record mode.
fn frame(
    world: &mut World,
    clips: &mut AnimationClips,
    timeline: &mut Timeline,
    root: Entity,
    edit: impl FnOnce(&mut World),
) -> usize {
    timeline.lift(world);
    timeline.begin_record(world, clips, Some(root));
    edit(world);
    timeline.end_record(world, clips)
}

#[test]
fn a_3d_gizmo_drag_keys_its_move_and_turn_at_the_playhead() {
    let (mut world, mut clips, path, root, cube, mut timeline) = scene();
    // A metre further along X, from where the pose has it.
    let keyed = frame(&mut world, &mut clips, &mut timeline, root, |world| {
        let shown = world.get::<Transform3D>(cube).expect("t").rotation;
        assert!(
            same_turn(shown, Quat::from_rotation_y(FRAC_PI_4), 1e-5),
            "the gizmo grabs what the pose shows"
        );
        drag(
            world,
            cube,
            Tool::Translate,
            Handle3D::Axis(Axis3::X),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(3.0, 0.0, 0.0),
        );
    });
    assert_eq!(keyed, 1, "the move alone");
    // Then a quarter more about Y: from +X of the cube to −Z of it.
    let keyed = frame(&mut world, &mut clips, &mut timeline, root, |world| {
        let at = world.get::<Transform3D>(cube).expect("t").translation;
        assert!(
            at.distance(Vec3::new(2.0, 0.0, 0.0)) < 1e-5,
            "the keyed move posed"
        );
        drag(
            world,
            cube,
            Tool::Rotate,
            Handle3D::Ring(Axis3::Y),
            at + Vec3::X,
            at + Vec3::NEG_Z,
        );
    });
    assert_eq!(keyed, 1, "the turn alone");

    let handle = clips.load(&path);
    let clip = clips.get(handle).clone();
    let turn = &clip.tracks[0];
    assert_eq!(turn.keys.len(), 3, "the turn keyed between its two");
    assert_eq!(turn.keys[1].time, 0.5);
    let Value::Quat(q) = turn.keys[1].value else {
        panic!("a rotation is keyed as a quaternion");
    };
    assert!(
        same_turn(q, Quat::from_rotation_y(FRAC_PI_4 + FRAC_PI_2), 1e-4),
        "an eighth and a quarter: {q}"
    );
    let moved = &clip.tracks[1];
    assert_eq!(
        (moved.target.as_str(), moved.property),
        ("Cube", Property::Translation3D)
    );
    let keys: Vec<(f32, Value)> = moved.keys.iter().map(|k| (k.time, k.value)).collect();
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[0], (0.0, Value::Vec3(Vec3::X)), "from where it stood");
    let Value::Vec3(v) = keys[1].1 else {
        panic!("a move is a Vec3")
    };
    assert!(keys[1].0 == 0.5 && v.distance(Vec3::new(2.0, 0.0, 0.0)) < 1e-5);
    assert_eq!(
        *world.get::<Transform3D>(cube).expect("t"),
        Transform3D::from_translation(Vec3::X),
        "the scene left as authored"
    );

    // The clip's own history takes the turn back.
    timeline.settle(&path, clips.get(handle), true);
    assert!(timeline.undo_redo(UndoAction::Undo, &mut clips));
    assert_eq!(clips.get(handle).tracks[0].keys.len(), 2);
}

#[test]
fn a_clip_read_out_of_a_model_takes_no_edit() {
    let (mut world, mut clips, _, root, _, mut timeline) = scene();
    let imported = AssetPath::new("models/hero.glb#Animation/Walk").expect("valid");
    world.insert(root, AnimationPlayer::new(imported.clone()));
    timeline.open(&imported);
    clips.load(&imported);
    assert!(!timeline.begin_record(&mut world, &mut clips, Some(root)));
    assert!(!timeline.record, "record turned off");
    timeline.copied = vec![crate::timeline::clipboard::CopiedKey {
        track: 0,
        target: String::new(),
        property: Property::Translation3D,
        value: Value::Vec3(Vec3::ONE),
        ease: fanalor_scene::keyframes::Ease::Linear,
    }];
    assert!(!timeline.paste_keys(&mut clips));
    timeline.selected = Some((0, 0));
    assert!(!timeline.delete_key(&mut clips));
    assert_eq!(timeline.cut_keys(&mut clips), 0);
    assert!(!timeline.undo_redo(UndoAction::Undo, &mut clips));
    assert!(timeline.dirty.is_empty());
}
