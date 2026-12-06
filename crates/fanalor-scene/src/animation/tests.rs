use super::*;

fn clip() -> SpriteAnimation {
    SpriteAnimation::new(vec![0, 1, 2, 3], 4.0)
}

#[test]
fn one_frame_passes_every_reciprocal_of_the_rate() {
    let mut animation = clip();

    assert_eq!(animation.advance(0.1), Some(0), "still inside the first");
    assert_eq!(animation.advance(0.2), Some(1), "0.3s at 4 fps");
    assert_eq!(animation.advance(0.25), Some(2));
}

#[test]
fn looping_wraps_back_to_the_first_frame() {
    let mut animation = clip();

    animation.advance(1.1);

    assert_eq!(animation.advance(0.0), Some(0), "one whole second wrapped");
}

#[test]
fn a_long_delta_keeps_the_phase_it_would_have_had() {
    // A frame that owes two seconds must not land where per-frame stepping
    // would have left it: a stall must not shift the cycle.
    let mut animation = clip();

    let frame = animation.advance(2.25);

    assert_eq!(frame, Some(1), "2.25s of a 1s cycle is a quarter in");
}

#[test]
fn not_looping_stops_on_the_last_frame_and_stays() {
    let mut animation = clip().with_looping(false);

    assert_eq!(animation.advance(5.0), Some(3));
    assert!(!animation.playing, "and says so");
    assert_eq!(animation.advance(5.0), None, "nothing further to write");
}

#[test]
fn a_rate_of_zero_or_less_freezes_rather_than_dividing() {
    let mut zero = SpriteAnimation::new(vec![0, 1], 0.0);
    let mut negative = SpriteAnimation::new(vec![0, 1], -8.0);
    let mut nonsense = SpriteAnimation::new(vec![0, 1], f32::NAN);

    assert_eq!(zero.advance(10.0), None);
    assert_eq!(negative.advance(10.0), None);
    assert_eq!(nonsense.advance(10.0), None);
}

#[test]
fn an_empty_clip_or_a_paused_one_changes_nothing() {
    let mut empty = SpriteAnimation::new(Vec::new(), 12.0);
    let mut paused = clip();
    paused.playing = false;

    assert_eq!(empty.advance(1.0), None);
    assert_eq!(paused.advance(1.0), None);
}

#[test]
fn restarting_plays_from_the_first_frame_again() {
    let mut animation = clip().with_looping(false);
    animation.advance(5.0);

    animation.restart();

    assert_eq!(animation.advance(0.0), Some(0));
}

#[test]
fn advancing_a_world_writes_the_sprites_frame() {
    let mut world = World::new();
    let entity = world.spawn();
    world.insert(entity, Sprite2D::default());
    world.insert(entity, clip());

    advance(&mut world, 0.3);

    assert_eq!(world.get::<Sprite2D>(entity).expect("the sprite").frame, 1);
}

#[test]
fn advancing_a_world_writes_a_3d_sprites_frame_too() {
    let mut world = World::new();
    let entity = world.spawn();
    world.insert(entity, crate::Sprite3D::default());
    world.insert(entity, clip());
    advance(&mut world, 0.3);
    assert_eq!(
        world
            .get::<crate::Sprite3D>(entity)
            .expect("the sprite")
            .frame,
        1
    );
}

#[test]
fn an_animation_without_a_sprite_is_skipped() {
    let mut world = World::new();
    let entity = world.spawn();
    world.insert(entity, clip());

    advance(&mut world, 0.3);

    assert!(world.get::<Sprite2D>(entity).is_none());
}

#[test]
fn where_a_clip_had_reached_is_not_saved() {
    let mut animation = clip();
    animation.advance(0.6);

    let text = ron::to_string(&animation).expect("serialize");
    let back: SpriteAnimation = ron::from_str(&text).expect("deserialize");

    assert!(!text.contains("elapsed"), "phase leaked into RON: {text}");
    assert_eq!(back.elapsed(), 0.0);
    assert_eq!(back.frames, animation.frames);
}

#[test]
fn a_clip_written_as_frames_alone_loops_at_the_default_rate() {
    let animation: SpriteAnimation = ron::from_str("(frames: [0, 1])").expect("deserialize");

    assert_eq!(animation.fps, SpriteAnimation::DEFAULT_FPS);
    assert!(animation.looping && animation.playing);
}
