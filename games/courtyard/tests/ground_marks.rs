//! What the players leave on the ground and what lies there, headless: a
//! footprint with each step, which fades and goes, and never more of them
//! than the project lets; dust with the steps of a run and at a landing,
//! and only on the ground; the ring where a tag would land, the size of
//! what it would meet.

use courtyard::{aim, dust, footprints, layers, Player};
use fanalor_core::{read_render_settings, Headless};
use fanalor_ecs::Entity;
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::hierarchy::children_of;
use fanalor_scene::{
    BodyType, Decal3D, DecalMark3D, Name, ParticleEmitter3D, RigidBody3D, Transform3D,
};

#[path = "support/netplay.rs"]
mod netplay;
#[path = "support/session.rs"]
mod session;

use session::{named, FRAME};

/// The courtyard alone, its player settled on its feet.
fn yard() -> Headless {
    let mut session = session::open(session::app(), 640, 360);
    session.step(30, FRAME);
    session
}

/// The footprints there are: where each is, and how much of it shows.
fn prints(session: &Headless) -> Vec<(Vec3, f32)> {
    let world = session.world();
    world
        .query::<Decal3D>()
        .filter(|(_, decal)| {
            matches!(&decal.mark, DecalMark3D::Picture(path) if path.as_str() == footprints::PICTURE)
        })
        .map(|(entity, decal)| (place(session, entity), decal.opacity_now()))
        .collect()
}

fn place(session: &Headless, entity: Entity) -> Vec3 {
    session
        .world()
        .get::<Transform3D>(entity)
        .expect("placed")
        .translation
}

/// How many specks of dust `player`'s feet have raised that still float.
fn specks(session: &Headless, player: Entity) -> usize {
    let world = session.world();
    let child = children_of(world, player)
        .into_iter()
        .find(|&child| {
            world
                .get::<Name>(child)
                .is_some_and(|name| name.as_str() == dust::DUST)
        })
        .expect("the player carries dust");
    world
        .get::<ParticleEmitter3D>(child)
        .expect("an emitter")
        .alive()
}

fn frames(seconds: f32) -> u32 {
    (seconds / FRAME).round() as u32
}

#[test]
fn each_step_leaves_a_print_on_the_ground_which_fades_and_goes() {
    let mut session = yard();
    assert!(prints(&session).is_empty(), "standing leaves none");
    session.press("move_forward");
    session.step(frames(2.0), FRAME);
    session.release("move_forward");
    session.step(frames(0.5), FRAME);
    let fresh = prints(&session);
    assert!((3..=6).contains(&fresh.len()), "{fresh:?}");
    for (at, shows) in &fresh {
        assert!(at.y.abs() < 0.02, "on the paving: {at}");
        assert!(at.z < 8.3 && at.z > 3.0, "along the walk: {at}");
        assert!(*shows > 0.5, "whole at first: {shows}");
    }
    // Two feet, two lines.
    let left = fresh.iter().filter(|(at, _)| at.x < 0.0).count();
    assert!(left > 0 && left < fresh.len(), "{fresh:?}");

    let whole = footprints::LIFETIME - footprints::FADE_OUT;
    session.step(frames(whole + footprints::FADE_OUT * 0.5 - 1.0), FRAME);
    let fading = prints(&session);
    assert_eq!(fading.len(), fresh.len(), "still there");
    for ((_, before), (_, now)) in fresh.iter().zip(&fading) {
        assert!(*now < before * 0.9, "{before}, then {now}");
    }
    session.step(frames(footprints::FADE_OUT), FRAME);
    assert!(prints(&session).is_empty(), "gone");
}

#[test]
fn there_are_never_more_prints_than_the_project_lets() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let limit = read_render_settings(&root).decal_limit as usize;
    assert!(
        limit < fanalor_render::render3d::MAX_DECALS,
        "the prints and the ring are all drawn: {limit}"
    );
    // There and back along the yard's south side at a run, each step a
    // print, until there have been more steps than the limit.
    let mut session = yard();
    let player = named(session.world(), "Player");
    session.press("run");
    let mut going = "move_right";
    session.press(going);
    let (mut steps, mut most) = (0, 0);
    while steps < limit + 20 {
        let x = place(&session, player).x;
        let turn = match going {
            "move_right" if x > 9.0 => Some("move_left"),
            "move_left" if x < -9.0 => Some("move_right"),
            _ => None,
        };
        if let Some(turn) = turn {
            session.release(going);
            session.press(turn);
            going = turn;
        }
        session.step(1, FRAME);
        steps += session
            .clip_events()
            .iter()
            .filter(|event| event.name == courtyard::steps::FOOTFALL)
            .count();
        most = most.max(prints(&session).len());
    }
    assert!(most <= limit, "{most} prints");
    assert_eq!(most, limit, "a runner leaves as many");
}

/// On a screen joined to a server the crates are kinematic, not dynamic: a
/// print left on one would stay in the air once it is pushed.
#[test]
fn in_a_match_a_step_on_a_crate_leaves_no_print_on_any_screen() {
    let mut game = netplay::Match::new();
    game.start();
    let walker = game.peer(0);
    // Two crates side by side, out on the open paving, the walker on them.
    let side = 0.5;
    for (name, x) in [("Crate 1", 0.0), ("Crate 2", 1.0)] {
        let at = Transform3D::from_translation(Vec3::new(-4.0 + x, side, 9.0));
        let world = game.server.world_mut();
        world.insert(named(world, name), at);
    }
    game.put(walker, Vec3::new(-4.3, side * 2.0 + 0.92, 9.0));
    game.step(60);
    let screen = &game.clients[0];
    let body = screen
        .world()
        .get::<RigidBody3D>(named(screen.world(), "Crate 1"));
    assert_eq!(body.expect("a body").body_type, BodyType::Kinematic);
    let near = |end: &Headless| {
        let on = |at: &Vec3| (at.x + 3.5).abs() < 1.1 && (at.z - 9.0).abs() < 0.6;
        let all = prints(end).into_iter().map(|(at, _)| at);
        all.filter(on).collect::<Vec<Vec3>>()
    };
    let before = game.clients.each_ref().map(near);
    let mut steps = 0;
    game.clients[0].press("move_right");
    for _ in 0..60 {
        game.step(1);
        let client = &game.clients[0];
        let player = fanalor_core::Net::owned_by(client.world(), walker).expect("its own");
        let at = netplay::at(client, player);
        let fired = client.clip_events().iter();
        let walked = fired.filter(|event| event.name == courtyard::steps::FOOTFALL);
        if at.y > side * 2.0 + 0.5 && at.x > -4.4 && at.x < -2.6 {
            steps += walked.count();
        }
    }
    assert!(steps > 0, "it did step on them");
    for (end, before) in game.clients.iter().zip(before) {
        assert_eq!(near(end), before, "on a crate");
    }
}

#[test]
fn a_run_raises_dust_a_walk_does_not_and_none_in_the_air() {
    let mut session = yard();
    let player = named(session.world(), "Player");
    session.press("move_forward");
    session.step(frames(2.0), FRAME);
    assert_eq!(specks(&session, player), 0, "a walk");
    session.press("run");
    let raised = (0..frames(1.0)).any(|_| {
        session.step(1, FRAME);
        specks(&session, player) > 0
    });
    assert!(raised, "a run");
    session.release("run");
    session.release("move_forward");
    session.step(frames(2.0), FRAME);
    assert_eq!(specks(&session, player), 0, "it settles");

    // Three metres up, over the yard: nothing on the way, a cloud and no
    // print of a step at the foot of it.
    let before = prints(&session).len();
    let at = place(&session, player);
    let up = Transform3D::from_translation(at + Vec3::Y * 3.0);
    session.world_mut().insert(player, up);
    let mut landed = false;
    for _ in 0..frames(2.0) {
        session.step(1, FRAME);
        let grounded = session
            .world()
            .get::<Player>(player)
            .expect("the player")
            .grounded;
        if !grounded {
            assert_eq!(specks(&session, player), 0, "in the air");
            assert!(prints(&session).len() <= before);
        } else if specks(&session, player) > 0 {
            landed = true;
            break;
        }
    }
    assert!(landed, "no dust at the landing");
    assert!(place(&session, player).y < 1.0, "it did fall");
}

#[test]
fn the_ring_lies_on_the_ground_a_tag_would_meet_and_not_past_its_reach() {
    let mut session = yard();
    // Off to the side of the crate the first frame's ray meets.
    let player = named(session.world(), "Player");
    session.world_mut().insert(
        player,
        Transform3D::from_translation(Vec3::new(-2.0, 0.92, 9.0)),
    );
    session.step(30, FRAME);
    let world = session.world();
    let (ring, player) = (named(world, aim::RING), named(world, "Player"));
    let decal = |session: &Headless| {
        session
            .world()
            .get::<Decal3D>(ring)
            .expect("a decal")
            .clone()
    };
    let shown = decal(&session);
    assert!(shown.opacity > 0.5);
    assert!((shown.size.x - aim::ON_THE_GROUND * 2.0).abs() < 1e-3);
    assert_eq!(shown.layers, layers::SCENERY, "on no player");
    let (at, from) = (place(&session, ring), place(&session, player));
    assert!(at.y.abs() < 0.05, "on the paving: {at}");
    let apart = at.distance(from);
    assert!(
        at.z < from.z && apart < courtyard::TAG_RANGE + 0.6,
        "ahead, in reach: {at} from {from}"
    );

    // Tagged, it is small, and grows back as the next one readies.
    session.press("tag");
    session.step(3, FRAME);
    session.release("tag");
    let small = decal(&session).size.x;
    session.step(frames(0.7), FRAME);
    let half = decal(&session).size.x;
    session.step(frames(1.0), FRAME);
    let whole = decal(&session).size.x;
    assert!(small < half && half < whole, "{small}, {half}, {whole}");
    assert!((whole - shown.size.x).abs() < 1e-3);

    // Stunned, it has no tag to aim; back on its feet, it has.
    let stun = |session: &mut Headless, seconds| {
        let world = session.world_mut();
        world.get_mut::<Player>(player).expect("the player").stunned = seconds;
        session.step(2, FRAME);
    };
    stun(&mut session, 1.0);
    assert_eq!(decal(&session).opacity, 0.0, "stunned");
    stun(&mut session, 0.0);
    assert!(decal(&session).opacity > 0.5);

    // Looking up, the tag meets nothing: no ring.
    session.press("look_up");
    session.step(frames(1.5), FRAME);
    session.release("look_up");
    assert_eq!(decal(&session).opacity, 0.0);
}

#[test]
fn in_a_match_the_ring_is_round_the_player_it_would_stun_on_that_screen_alone() {
    let mut game = netplay::Match::with_screens(Vec2::new(640.0, 360.0));
    game.start();
    let (shooter, other) = (game.peer(0), game.peer(1));
    game.put(shooter, Vec3::new(2.0, 0.92, 11.0));
    game.put(other, Vec3::new(2.0, 0.92, 6.5));
    game.step(60);
    let world = game.clients[0].world();
    let seen = fanalor_core::Net::owned_by(world, other).expect("the other, on this screen");
    let feet = netplay::at(&game.clients[0], seen) - Vec3::Y * 0.9;
    let ring = named(world, aim::RING);
    let shown = world.get::<Decal3D>(ring).expect("a decal");
    assert!((shown.size.x - aim::ROUND_A_PLAYER * 2.0).abs() < 1e-3);
    let at = netplay::at(&game.clients[0], ring);
    assert!(at.distance(feet) < 0.1, "{at}, the other's feet {feet}");

    // The server lays none: it has no screen.
    let world = game.server.world();
    let ring = world.get::<Decal3D>(named(world, aim::RING));
    assert_eq!(ring.expect("a decal").opacity, 0.0);
    // And each screen makes its own steps of both players.
    game.clients[1].press("move_left");
    game.step(120);
    for (end, want) in [
        (&game.clients[0], true),
        (&game.clients[1], true),
        (&game.server, false),
    ] {
        assert_eq!(!prints(end).is_empty(), want);
    }
}
