//! A tagged player falls as a ragdoll on every client for its stun and
//! stands again when it ends; the server never drops one (stage 177b): a
//! dedicated server and two clients over the lossy, late link of
//! `support/netplay.rs`, one tagging the other as it stands.
//!
//! On each client — the shooter's, drawing the target as replication
//! brings it, and the target's own, predicting it — the target's hips
//! fall below 0.4 m within 1 s of the stun reaching it, and one frame
//! after its stun ends the hips stand where the clip holds them again,
//! with no part left; its ragdoll was switched on once and off once, no
//! flicker between. On the server there is never a part, and the
//! target's capsule does not move while it lies on the screens; nor does
//! the target's own predicted capsule.
//!
//! Its own binary, as `tag.rs` is: a match fills the process's log.

use fanalor_core::net::PeerId;
use fanalor_core::{Headless, Net};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_scene::hierarchy::{descendants, drawn_matrix_3d};
use fanalor_scene::{Name, Ragdoll3D, RagdollPart3D};

#[path = "support/netplay.rs"]
mod netplay;

use netplay::{at, Match, FRAME};

/// `peer`'s player on `end`.
fn player(end: &Headless, peer: PeerId) -> Entity {
    Net::owned_by(end.world(), peer).expect("the player is there")
}

/// How high `peer`'s player's hips are drawn on `end`, metres.
fn hips(end: &Headless, peer: PeerId) -> f32 {
    let world = end.world();
    let hips = descendants(world, player(end, peer))
        .into_iter()
        .find(|&e| world.get::<Name>(e).is_some_and(|n| n.as_str() == "Hips"))
        .expect("the model's hips");
    drawn_matrix_3d(world, hips).translation.y
}

/// Whether `peer`'s player's ragdoll is on, on `end`.
fn ragdoll_on(end: &Headless, peer: PeerId) -> bool {
    let world = end.world();
    descendants(world, player(end, peer))
        .into_iter()
        .find_map(|e| world.get::<Ragdoll3D>(e))
        .expect("the model's ragdoll")
        .active
}

fn parts(end: &Headless) -> usize {
    end.world().query::<RagdollPart3D>().count()
}

fn stunned(end: &Headless, peer: PeerId) -> bool {
    end.world()
        .get::<courtyard::Player>(player(end, peer))
        .expect("a player")
        .stunned
        > 0.0
}

/// What one client saw of the target's stun.
#[derive(Debug, Default)]
struct Seen {
    /// Frames from its stun reaching this client to the hips under 0.4 m.
    fell_in: Option<u32>,
    /// Frames its stun has lasted here so far.
    stunned_for: u32,
    /// The hips one frame after the stun ended here, and how many parts.
    after: Option<(f32, usize)>,
    /// Its stun ended last frame: the next is the one looked at.
    ended: bool,
    /// Its ragdoll last frame, and how often it went on and went off.
    on: bool,
    switched_on: u32,
    switched_off: u32,
}

#[test]
fn a_tagged_player_falls_on_every_client_for_its_stun_and_never_on_the_server() {
    let mut game = Match::new();
    game.start();
    let (shooter, target) = (game.peer(0), game.peer(1));
    // The target stands 3.5 m in front of the shooter's camera, which
    // looks down −Z.
    game.put(shooter, Vec3::new(2.0, 0.92, 11.5));
    game.put(target, Vec3::new(2.0, 0.92, 8.0));
    game.step(120);
    let standing = [0, 1].map(|c| hips(&game.clients[c], target));
    for (c, height) in standing.iter().enumerate() {
        assert!(
            *height > 0.8,
            "client {c}: the target stands, hips at {height}"
        );
    }
    // Every end has the ragdoll, off.
    for end in std::iter::once(&game.server).chain(&game.clients) {
        let world = end.world();
        let ragdolls: Vec<&Ragdoll3D> = world.query::<Ragdoll3D>().map(|(_, r)| r).collect();
        assert_eq!(ragdolls.len(), 2, "one a player");
        assert!(ragdolls.iter().all(|r| !r.active && r.bones.len() == 11));
    }

    game.clients[0].press("tag");
    let tagged = game.until(5.0, |g| stunned(&g.server, target));
    game.clients[0].release("tag");
    assert!(tagged, "the shooter's tag stunned the target on the server");
    let on_server = game.on_server(target);
    let server_from = at(&game.server, on_server);
    let own_from = at(&game.clients[1], player(&game.clients[1], target));

    let mut seen = [Seen::default(), Seen::default()];
    for _ in 0..(2.5 / FRAME) as u32 {
        game.step(1);
        assert_eq!(parts(&game.server), 0, "the server never drops one");
        assert!(game
            .server
            .world()
            .query::<Ragdoll3D>()
            .all(|(_, r)| !r.active));
        let moved = at(&game.server, on_server).distance(server_from);
        assert_eq!(moved, 0.0, "the server's capsule stands still");
        let own = at(&game.clients[1], player(&game.clients[1], target));
        assert_eq!(own.distance(own_from), 0.0, "its prediction too");
        for (c, seen) in seen.iter_mut().enumerate() {
            let client = &game.clients[c];
            let on = ragdoll_on(client, target);
            if on != seen.on {
                if on {
                    seen.switched_on += 1;
                } else {
                    seen.switched_off += 1;
                }
                seen.on = on;
            }
            if seen.ended && seen.after.is_none() {
                seen.after = Some((hips(client, target), parts(client)));
            }
            if stunned(client, target) {
                seen.stunned_for += 1;
                if seen.fell_in.is_none() && hips(client, target) < 0.4 {
                    seen.fell_in = Some(seen.stunned_for);
                }
            } else if seen.stunned_for > 0 && !seen.ended {
                seen.ended = true;
            }
        }
    }
    for (c, seen) in seen.iter().enumerate() {
        let fell_in = seen
            .fell_in
            .unwrap_or_else(|| panic!("client {c}: the hips fell under 0.4 m: {seen:?}"));
        assert!(
            fell_in as f32 * FRAME <= 1.0,
            "client {c}: under 0.4 m {fell_in} frames into the stun"
        );
        let (after, left) = seen
            .after
            .unwrap_or_else(|| panic!("client {c}: the stun ended: {seen:?}"));
        assert_eq!(left, 0, "client {c}: no part after the stun");
        assert_eq!(
            (seen.switched_on, seen.switched_off),
            (1, 1),
            "client {c}: on once and off once, no flicker: {seen:?}"
        );
        assert!(
            (after - standing[c]).abs() < 0.03,
            "client {c}: the hips back at {after}, stood at {}",
            standing[c]
        );
    }
}
