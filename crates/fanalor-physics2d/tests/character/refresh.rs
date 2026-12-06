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
