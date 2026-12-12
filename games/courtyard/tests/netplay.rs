//! The courtyard networked: a dedicated server and two clients in one
//! process, over a link that waits 60 ms, jitters and loses one datagram
//! in twenty (`support/netplay.rs`). The lobby readies and starts the
//! match, each player's model under it and the door and crates there on
//! every client; a crate one player pushes is where the server put it on both
//! clients; a gem a client's player walks through is not taken until the
//! server takes it; a player out of reach — on the tower's top floor, over
//! the other's head — is gone from the other's world and back as it comes
//! down; and a client's thumb on its touch stick walks its player on the
//! server, a finger read into the same actions — and sent as the same
//! `Steer` — as a key (stage 171).

use fanalor_core::input::TouchPhase;
use fanalor_core::net::{LinkConditions, LobbyEvent, LobbyPhase};
use fanalor_core::Net;
use fanalor_render::glam::{Vec2, Vec3};

#[path = "support/session.rs"]
mod session;

#[path = "support/netplay.rs"]
mod netplay;

use netplay::{at, Match};

#[test]
fn the_lobby_readies_both_players_and_starts_the_match() {
    let mut game = Match::new();
    let frames = game.start();
    eprintln!("started in {frames} frames");
    let peers = game.peers();
    for (i, client) in game.clients.iter().enumerate() {
        let lobby = client.net().lobby().expect("a lobby");
        assert_eq!(lobby.lobby().phase(), LobbyPhase::Playing);
        assert_eq!(lobby.lobby().entries().len(), 2);
        assert!(lobby.lobby().entries().iter().all(|entry| entry.ready));
        assert!(
            game.lobby_events[i].contains(&LobbyEvent::Started),
            "{:?}",
            game.lobby_events[i]
        );
    }
    // Each player's model and feet hang under it on every client, through
    // the snapshots after the spawn: the prefab's children follow its root
    // to the server's id (stage 162 — they were cut loose, drawn at the
    // origin).
    game.step(120);
    for (i, client) in game.clients.iter().enumerate() {
        for &peer in &peers {
            let player = Net::owned_by(client.world(), peer).expect("every player");
            let parts = fanalor_scene::hierarchy::children_of(client.world(), player);
            let names: Vec<&str> = parts
                .iter()
                .filter_map(|&part| client.world().get::<fanalor_scene::Name>(part))
                .map(|name| name.as_str())
                .collect();
            assert!(
                names.contains(&"Model") && names.contains(&"Feet"),
                "client {i}: {peer}'s player has the parts {names:?}"
            );
            // By the id it is known by, so the next pass over the parents
            // (a body back from out of interest) keeps them.
            let id = client
                .world()
                .get::<fanalor_scene::SceneId>(player)
                .copied();
            for part in parts {
                let link = client.world().get::<fanalor_scene::Parent>(part);
                assert_eq!(link.map(|l| l.id), id, "client {i}: {peer}'s part {part:?}");
            }
        }
    }
    // The level's bodies are on every client however far: the door is
    // 21 m from the spawn, past the interest radius, and was taken out of
    // a client's world there (stage 162), its doorway standing open.
    for (i, client) in game.clients.iter().enumerate() {
        for name in ["Door", "Crate 1", "Crate 2", "Crate 3"] {
            let there = client
                .world()
                .query::<fanalor_scene::Name>()
                .any(|(_, n)| n.as_str() == name);
            assert!(there, "client {i} has no {name}");
        }
    }
    let server = game.server.net().lobby().expect("the server's lobby");
    assert_eq!(server.lobby().phase(), LobbyPhase::Playing);
    // A player each, where its spawn point is, on the server.
    for peer in peers {
        let player = game.on_server(peer);
        let spawn = courtyard::spawn_point(peer);
        let stands = at(&game.server, player);
        assert!(
            stands.distance(spawn) < 0.2,
            "{peer} stands at {stands}, spawned at {spawn}"
        );
    }
}

#[test]
fn both_clients_see_the_same_crate_pushed() {
    let mut game = Match::new();
    game.start();
    let pusher = game.peer(0);
    let crate_on = |end: &fanalor_core::Headless| session::named(end.world(), "Crate 1");
    let from = at(&game.server, crate_on(&game.server));

    // Behind the first crate, walking into it: the server's physics pushes
    // it, and each client is sent where it went.
    game.put(pusher, Vec3::new(from.x, 0.92, from.z + 1.5));
    game.step(30);
    game.clients[0].press("move_forward");
    game.step(150);
    game.clients[0].release("move_forward");
    // Settled, and the last snapshots through the link.
    game.step(90);

    let there = at(&game.server, crate_on(&game.server));
    assert!(there.z < from.z - 0.5, "pushed: {from} to {there}");
    for (i, client) in game.clients.iter().enumerate() {
        let seen = at(client, crate_on(client));
        assert!(
            seen.distance(there) < 0.02,
            "client {i} sees the crate at {seen}, the server has it at {there}"
        );
    }
    eprintln!("the crate went from {from} to {there} on every end");
}

#[test]
fn a_far_player_leaves_a_client_and_comes_back_on_approach() {
    let mut game = Match::new();
    game.start();
    let (watcher, climber) = (game.peer(0), game.peer(1));
    let seen = |game: &Match| Net::owned_by(game.clients[0].world(), climber).is_some();
    assert!(seen(&game), "near at the start");

    // The watcher in the garden by the tower; the climber on its top
    // floor, the last flight's landing: over the watcher, 16 m up.
    game.put(watcher, Vec3::new(-9.0, 0.92, -13.5));
    game.put(climber, Vec3::new(-3.75, 17.12, -17.25));
    assert!(
        game.until(3.0, |game| !seen(game)),
        "the climber is out of interest on the tower"
    );
    // Still there for itself, and on the server.
    assert!(Net::owned_by(game.clients[1].world(), climber).is_some());

    // Down the last flight: back in reach before its foot.
    game.clients[1].press("move_left");
    let back = game.until(8.0, seen);
    game.clients[1].release("move_left");
    let came = at(&game.server, game.on_server(climber));
    assert!(back, "never came back; the climber got to {came}");
    assert!(
        came.y > 12.15 && came.x < -4.5,
        "came back on the flight, by height: {came}"
    );
    let drawn = Net::owned_by(game.clients[0].world(), climber).expect("back");
    assert!(
        at(&game.clients[0], drawn).distance(came) < 1.5,
        "drawn near where it is: {} and {came}",
        at(&game.clients[0], drawn)
    );
    eprintln!("the climber came back at {came}");
}

#[test]
fn a_gem_is_taken_by_the_server_not_by_a_client_s_prediction() {
    let mut game = Match::new();
    game.start();
    let walker = game.peer(0);
    let gem = |end: &fanalor_core::Headless| {
        end.world()
            .query::<fanalor_scene::Name>()
            .any(|(_, name)| name.as_str() == "Gem 1")
    };
    let gem_at = at(&game.server, session::named(game.server.world(), "Gem 1"));
    // Behind the first gem; the server, then the client, put it there.
    game.put(walker, Vec3::new(gem_at.x, 0.92, gem_at.z + 1.5));
    game.step(30);
    // The server hears nothing more from it: its player stays put there,
    // while the client predicts its own walking on through the gem.
    game.links[0].set(LinkConditions {
        loss: 1.0,
        ..netplay::link()
    });
    game.clients[0].press("move_forward");
    game.step(90);
    let mine = Net::owned_by(game.clients[0].world(), walker).expect("its own player");
    let walked = at(&game.clients[0], mine);
    assert!(
        walked.z < gem_at.z - 0.5,
        "predicted through the gem: {walked}"
    );
    assert!(gem(&game.clients[0]), "the client took nothing itself");
    assert!(gem(&game.server), "nor did the server, which never saw it");
    // Heard again: the server walks it there, takes the gem, and both
    // clients are told.
    game.links[0].set(netplay::link());
    game.step(90);
    game.clients[0].release("move_forward");
    game.step(60);
    assert!(!gem(&game.server), "the server took it");
    for client in &game.clients {
        assert!(!gem(client), "gone on every client");
    }
    let player = game.on_server(walker);
    let gems = game
        .server
        .world()
        .get::<courtyard::Player>(player)
        .expect("a player")
        .gems;
    assert_eq!(gems, 1);
}

#[test]
fn a_client_s_thumb_walks_its_player_on_the_server() {
    let mut game = Match::new();
    game.start();
    let me = game.peer(0);
    game.step(60);
    game.clients[0]
        .input_mut()
        .set_screen(Vec2::new(1200.0, 600.0));
    let on_server = game.on_server(me);
    let from = at(&game.server, on_server);

    // A thumb in client 0's bottom-left corner slid right a whole stick's
    // radius (a twelfth of 600 px), held a second; a second and a half
    // later the player has stopped on both ends, the server having stepped
    // every input the client sent.
    let (thumb, pushed) = (Vec2::new(200.0, 500.0), Vec2::new(250.0, 500.0));
    let client = &mut game.clients[0];
    client.input_mut().on_touch(1, TouchPhase::Started, thumb);
    client.input_mut().on_touch(1, TouchPhase::Moved, pushed);
    // The fastest the server moved it while the thumb was down: a full
    // push runs, so the walk's 2 m/s is not enough.
    let mut fastest = 0.0_f32;
    for _ in 0..60 {
        game.step(1);
        let player = game.server.world().get::<courtyard::Player>(on_server);
        let speed = player.map_or(0.0, |p| p.ground_velocity().length());
        fastest = fastest.max(speed);
    }
    game.clients[0]
        .input_mut()
        .on_touch(1, TouchPhase::Ended, pushed);
    game.step(90);

    let walked = (at(&game.server, on_server) - from).with_y(0.0);
    eprintln!(
        "the client's thumb walked {:.2} m on the server",
        walked.length()
    );
    let run = game
        .server
        .world()
        .get::<courtyard::Player>(on_server)
        .expect("a player")
        .run_speed;
    eprintln!("its fastest on the server: {fastest:.2} m/s");
    assert!(
        (fastest - run).abs() < 0.05,
        "on the server it went at most {fastest} m/s, not the run's {run}"
    );
    // A walk-only thumb goes 2.00 m in that second at most.
    assert!(walked.length() > 2.7, "on the server it walked {walked}");
    // Its own world, predicted and corrected, agrees.
    let mine = Net::owned_by(game.clients[0].world(), me).expect("its player");
    let seen = at(&game.clients[0], mine);
    let apart = seen.distance(at(&game.server, on_server));
    eprintln!("the client has it {apart:.4} m from the server");
    assert!(apart < 0.05, "the client has it {apart} m from the server");
}
