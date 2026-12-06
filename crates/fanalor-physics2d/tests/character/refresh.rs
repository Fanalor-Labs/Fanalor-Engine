//! A contact re-derived where the character stands (stage 156): what a
//! prediction rolled back to the server's state needs before it replays.

use super::*;
use fanalor_physics2d::refresh_contact;
use fanalor_scene::CharacterContact2D;

#[test]
fn a_contact_emptied_by_a_rollback_is_re_derived_and_the_snap_holds() {
    for refreshed in [false, true] {
        let mut world = World::new();
        // A slope rising to the right at 30°.
        let slope = block(
            &mut world,
            Vec2::ZERO,
            Vec2::new(20.0, 0.5),
            30f32.to_radians(),
        );
        let me = character(&mut world, Vec2::new(0.0, 1.5));
        run(&mut world, me, Vec2::ZERO, None, 60);
        assert!(body(&world, me).is_on_floor());
        // Down it at 3 across: only the snap keeps it on.
        let velocity = run(&mut world, me, Vec2::ZERO, Some(-3.0), 5);
        assert!(body(&world, me).is_on_floor());
        let before = at(&world, me);

        if let Some(body) = world.get_mut::<CharacterBody2D>(me) {
            body.contact = CharacterContact2D::default();
        }
        if refreshed {
            let contact = refresh_contact(&mut world, me).expect("a character");
            assert!(contact.on_floor && !contact.on_wall && !contact.on_ceiling);
            assert_eq!(contact.floor, Some(slope));
            let normal = Vec2::from_angle(30f32.to_radians()).rotate(Vec2::Y);
            assert!(
                (contact.floor_normal - normal).length() < 1e-3,
                "{contact:?}"
            );
            assert_eq!(contact.floor_pose.map(|p| p.1), Some(30f32.to_radians()));
            assert_eq!(at(&world, me), before, "not moved");
            assert_eq!(body(&world, me).contact, contact, "stored");
        }
        run(&mut world, me, velocity, Some(-3.0), 1);
        assert_eq!(
            body(&world, me).is_on_floor(),
            refreshed,
            "refreshed {refreshed}: the first move after the rollback snapped"
        );
    }
}

#[test]
fn in_the_air_or_against_a_wall_it_touches_only_a_floor_below() {
    let mut world = World::new();
    let ground = floor(&mut world);
    // A wall whose face is at x = 2.
    block(&mut world, Vec2::new(2.5, 1.0), Vec2::new(0.5, 1.0), 0.0);
    let me = character(&mut world, Vec2::new(0.0, 1.0));
    run(&mut world, me, Vec2::ZERO, Some(4.0), 60);
    assert!(body(&world, me).is_on_floor() && body(&world, me).is_on_wall());
    let contact = refresh_contact(&mut world, me).expect("a character");
    assert!(
        contact.on_floor && !contact.on_wall,
        "a move of nothing: {contact:?}"
    );
    assert_eq!(contact.floor, Some(ground));

    if let Some(t) = world.get_mut::<Transform2D>(me) {
        t.translation.y += 1.0;
    }
    let contact = refresh_contact(&mut world, me).expect("a character");
    assert_eq!(contact, CharacterContact2D::default());
    assert!(
        refresh_contact(&mut world, ground).is_none(),
        "no character"
    );
}

/// A character walked a few ticks down a 30° slope, so it rests on it as
/// a walk leaves it: the slope, the character and its velocity.
fn walked_down_a_slope(world: &mut World) -> (Entity, Entity, Vec2) {
    let slope = block(world, Vec2::ZERO, Vec2::new(20.0, 0.5), 30f32.to_radians());
    let me = character(world, Vec2::new(0.0, 1.5));
    run(world, me, Vec2::ZERO, None, 60);
    let velocity = run(world, me, Vec2::ZERO, Some(-3.0), 5);
    assert!(body(world, me).is_on_floor());
    (slope, me, velocity)
}

/// What can sit inside a character's skin beside or above it, placed
/// against a character centred at `at`: a crate a centimetre in from the
/// side, a wall half a hundredth in, and a ceiling half a hundredth above
/// the skin, within the lift a refresh casts from.
fn intruders(at: Vec2) -> [(&'static str, Vec2, Vec2); 3] {
    let skin = CharacterBody2D::default().skin;
    [
        (
            "a crate in the skin at the side",
            at + Vec2::new(0.25 + skin - 0.01 + 0.1, 0.15),
            Vec2::splat(0.1),
        ),
        (
            "a wall half a thousandth into the skin",
            at + Vec2::new(0.25 + skin - 0.0005 + 0.5, 0.0),
            Vec2::new(0.5, 3.0),
        ),
        (
            "a low ceiling within reach",
            at + Vec2::new(0.0, 0.25 + skin + 0.005 + 0.5),
            Vec2::new(1.0, 0.5),
        ),
    ]
}

/// Found at stage 156's review: the cast kept only the nearest hit, and
/// anything overlapping the grown shape is met at once, whatever its
/// normal — so a crate, a wall or a ceiling in the skin hid the floor.
#[test]
fn something_in_the_skin_beside_or_above_does_not_hide_the_floor() {
    let mut world = World::new();
    let (slope, me, _) = walked_down_a_slope(&mut world);
    let normal = Vec2::from_angle(30f32.to_radians()).rotate(Vec2::Y);
    let mut wrong = Vec::new();
    for (what, at, half) in intruders(super::at(&world, me)) {
        let intruder = block(&mut world, at, half, 0.0);
        let contact = refresh_contact(&mut world, me).expect("a character");
        let stands = contact.on_floor
            && contact.floor == Some(slope)
            && (contact.floor_normal - normal).length() < 1e-3
            && !contact.on_wall
            && !contact.on_ceiling;
        if !stands {
            wrong.push(format!("{what}: {contact:?}"));
        }
        world.despawn(intruder);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The walk down the slope continued from a refreshed contact ends where
/// it does from the contact the last move kept, a crate pressed against
/// the character or not: what a predicted player pushing one replays.
#[test]
fn the_walk_from_a_refreshed_contact_beside_a_crate_is_the_kept_ones() {
    let ends = [false, true].map(|refreshed| {
        let mut world = World::new();
        let (_, me, velocity) = walked_down_a_slope(&mut world);
        let (_, at, half) = intruders(super::at(&world, me))[0];
        block(&mut world, at, half, 0.0);
        if refreshed {
            if let Some(body) = world.get_mut::<CharacterBody2D>(me) {
                body.contact = CharacterContact2D::default();
            }
            refresh_contact(&mut world, me).expect("a character");
        }
        run(&mut world, me, velocity, Some(-3.0), 1);
        assert!(body(&world, me).is_on_floor(), "refreshed {refreshed}");
        super::at(&world, me)
    });
    let error = (ends[1] - ends[0]).length();
    assert!(error < 1e-4, "{error} from the kept contact's move");
}
