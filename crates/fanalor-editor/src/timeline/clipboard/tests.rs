//! Copy, paste and cut of keys between and within clips.

use super::*;
use fanalor_render::glam::Vec2;

fn clip() -> AnimationClip {
    let mut arm = Track::new("arm", Property::Rotation2D);
    arm.set_key(0.0, Value::Float(0.0));
    arm.set_key(0.5, Value::Float(1.0));
    let mut root = Track::new("", Property::Translation2D);
    root.set_key(0.5, Value::Vec2(Vec2::new(2.0, 0.0)));
    root.set_key(1.0, Value::Vec2(Vec2::ZERO));
    AnimationClip {
        tracks: vec![arm, root],
        ..AnimationClip::default()
    }
}

#[test]
fn a_key_pasted_at_the_playhead_lands_there_in_its_own_track() {
    let mut clip = clip();
    let copied = copy(&clip, Some((0, 1)), 0.0);
    assert_eq!(copied.len(), 1);
    let landed = paste(&mut clip, &copied, 1.25, None);
    assert_eq!(landed, [(0, 2)]);
    let key = clip.tracks[0].keys[2];
    assert_eq!((key.time, key.value), (1.25, Value::Float(1.0)));
}

#[test]
fn the_keys_at_the_playhead_copy_as_a_column_and_paste_keeping_their_tracks() {
    let mut clip = clip();
    let copied = copy(&clip, None, 0.5);
    assert_eq!(copied.len(), 2, "the arm's and the root's at 0.5");
    paste(&mut clip, &copied, 2.0, Some(0));
    assert_eq!(clip.tracks[0].keys.last().map(|k| k.time), Some(2.0));
    assert_eq!(
        clip.tracks[1].keys.last().map(|k| k.value),
        Some(Value::Vec2(Vec2::new(2.0, 0.0))),
        "two keys go to their own tracks, whatever is selected"
    );
}

#[test]
fn one_key_goes_into_the_selected_track_of_its_property_or_its_own() {
    let mut clip = clip();
    let copied = copy(&clip, Some((1, 0)), 0.0);
    let mut lamp = Track::new("lamp", Property::Translation2D);
    lamp.set_key(0.0, Value::Vec2(Vec2::ZERO));
    clip.tracks.push(lamp);
    assert_eq!(paste(&mut clip, &copied, 0.75, Some(2)), [(2, 1)]);
    assert_eq!(
        paste(&mut clip, &copied, 0.75, Some(0)),
        [(1, 1)],
        "a rotation track takes no position"
    );

    let mut empty = AnimationClip::default();
    assert_eq!(paste(&mut empty, &copied, 0.0, None), [(0, 0)]);
    assert_eq!(empty.tracks[0].property, Property::Translation2D);
    assert!(copy(&empty, None, 9.0).is_empty());
}

#[test]
fn a_number_of_another_property_is_not_pasted_into_a_track() {
    let mut clip = clip();
    let mut lamp = Track::new("lamp", Property::PointLight2DIntensity);
    lamp.set_key(0.0, Value::Float(3.0));
    clip.tracks.push(lamp);
    let copied = copy(&clip, Some((2, 0)), 0.0);
    // Selected: the arm's rotation, a float as well.
    assert_eq!(paste(&mut clip, &copied, 0.5, Some(0)), [(2, 1)]);
    assert_eq!(clip.tracks[0].keys.len(), 2, "the rotation is untouched");
}

#[test]
fn keys_of_two_tracks_of_one_property_go_back_to_their_own() {
    let mut clip = clip();
    let mut twin = Track::new("arm", Property::Rotation2D);
    twin.set_key(0.0, Value::Float(5.0));
    clip.tracks.push(twin);
    let copied = copy(&clip, None, 0.0);
    assert_eq!(copied.len(), 2, "the arm's two rotations at 0");
    paste(&mut clip, &copied, 3.0, None);
    let last = |t: usize| clip.tracks[t].keys.last().map(|k| (k.time, k.value));
    assert_eq!(last(0), Some((3.0, Value::Float(0.0))));
    assert_eq!(
        last(2),
        Some((3.0, Value::Float(5.0))),
        "not merged into the first"
    );
}
