//! A tag that hit on its shooter's screen hits on the server: a
//! dedicated server and two clients over a link that waits 60 ms, jitters
//! and loses one datagram in twenty (`support/netplay.rs`); one player
//! runs back and forth across the other's view, and the other holds the
//! tag while its screen draws the runner ahead. The shooter draws the
//! runner a round trip and a buffer behind; the server casts each tag's
//! ray with the players put back to the tick the shooter saw (stage 156's
//! 3D rewind), never further back than `max_rewind` — and at a run, where
//! the runner is by then a tag would miss.
//!
//! Each hit stuns the runner on the server; and a tag held down every
//! tick fires no more often than the cooldown lets.
//!
//! Both ends' words come from the game's log — the shooter's "meets … on
//! its screen", the server's "hits …, N ticks back" — matched by the tag's
//! number. Alone in its binary: the log is the process's.

use std::collections::HashMap;

use fanalor_core::logging::LogCapture;
use fanalor_core::Net;
use fanalor_render::glam::Vec3;

#[path = "support/netplay.rs"]
mod netplay;

use netplay::Match;

/// The longest the server rewinds, in ticks: the courtyard's
/// `max_rewind` at its tick rate.
fn max_rewind_ticks() -> f32 {
    let lag = courtyard::replication_config()
        .lag_compensation
        .expect("the courtyard compensates lag");
    lag.max_rewind.as_secs_f32() / netplay::FRAME
}

/// What each end said of a tag, by its number.
#[derive(Debug, Default)]
struct Said {
    /// The shooter's screen: whether it met the target.
    screen: HashMap<u16, bool>,
    /// The server: how far back it hit, or `None` for a miss.
    server: HashMap<u16, Option<f32>>,
    /// The server's hits the runner had left by then: tested now, misses.
    gone_by_then: usize,
}

fn read(capture: &mut LogCapture, shooter: &str, target: &str, said: &mut Said) {
    let screen = format!("courtyard: {shooter}'s tag ");
    for line in capture.drain() {
        let Some(rest) = line.message.strip_prefix(&screen) else {
            continue;
        };
        let (number, what) = rest.split_once(' ').expect("a numbered tag");
        let number: u16 = number.parse().expect("a tag's number");
        if what == format!("meets {target} on its screen") {
            said.screen.insert(number, true);
        } else if what == "misses on its screen" {
            said.screen.insert(number, false);
        } else if what == "misses" {
            said.server.insert(number, None);
        } else if let Some(hit) = what.strip_prefix(&format!("hits {target}, ")) {
            let back: f32 = hit
                .split(' ')
                .next()
                .and_then(|n| n.parse().ok())
                .expect("ticks back");
            said.server.insert(number, Some(back));
            if hit.ends_with("(where it is now, a miss)") {
                said.gone_by_then += 1;
            }
        }
    }
}

#[test]
fn a_tag_that_hit_on_the_shooter_s_screen_hits_on_the_server_within_max_rewind() {
    fanalor_core::logging::init(false);
    let mut capture = fanalor_core::logging::capture();
    let mut game = Match::new();
    game.start();
    let (shooter, runner) = (game.peer(0), game.peer(1));
    let (shooter_name, runner_name) = (shooter.to_string(), runner.to_string());

    // The shooter by the yard's south wall, its camera down −Z; the
    // runner's track 5 m ahead of it, across its view.
    game.put(shooter, Vec3::new(2.0, 0.92, 11.5));
    game.put(runner, Vec3::new(-1.0, 0.92, 6.5));
    game.step(60);
    capture.drain();
    let mut said = Said::default();
    let mut stunned_after_hits = 0;
    game.clients[1].press("run");
    let mut going = "move_right";
    game.clients[1].press(going);
    for _ in 0..(8.0 / netplay::FRAME) as u32 {
        // The runner turns at each end of its track.
        let x = netplay::at(&game.server, game.on_server(runner)).x;
        let turn = match going {
            "move_right" if x > 5.0 => Some("move_left"),
            "move_left" if x < -1.5 => Some("move_right"),
            _ => None,
        };
        if let Some(turn) = turn {
            game.clients[1].release(going);
            game.clients[1].press(turn);
            going = turn;
        }
        // The shooter holds the tag while its screen draws the runner
        // ahead of it.
        if ahead(&game.clients[0], shooter, runner) {
            game.clients[0].press("tag");
        } else {
            game.clients[0].release("tag");
        }
        let hits_before = server_hits(&said);
        game.step(1);
        read(&mut capture, &shooter_name, &runner_name, &mut said);
        // A hit the server judged this frame stunned the runner there.
        if server_hits(&said) > hits_before {
            stunned_after_hits += 1;
            let target = game.on_server(runner);
            let stunned = game
                .server
                .world()
                .get::<courtyard::Player>(target)
                .expect("the runner")
                .stunned;
            assert!(stunned > 0.0, "a hit stuns: {stunned}");
        }
    }
    game.clients[0].release("tag");
    game.clients[1].release(going);
    // The last tags' inputs through the link.
    for _ in 0..30 {
        game.step(1);
        read(&mut capture, &shooter_name, &runner_name, &mut said);
    }
    assert_eq!(capture.missed(), 0, "the log ring kept up");
    eprintln!("{said:?}");

    let hits_on_screen: Vec<u16> = said
        .screen
        .iter()
        .filter(|(_, hit)| **hit)
        .map(|(n, _)| *n)
        .collect();
    assert!(
        hits_on_screen.len() >= 2,
        "the shooter saw its tags meet the runner: {said:?}"
    );
    let mut judged = 0;
    for n in hits_on_screen {
        // A tag whose input the link lost twice over never reached the
        // server: nothing to judge.
        let Some(verdict) = said.server.get(&n) else {
            continue;
        };
        judged += 1;
        let back = verdict.unwrap_or_else(|| panic!("tag {n} hit on screen, missed on the server"));
        assert!(
            back > 0.0 && back <= max_rewind_ticks(),
            "tag {n} tested {back} ticks back"
        );
    }
    assert!(judged >= 2, "the server judged the tags: {said:?}");
    assert!(
        said.gone_by_then >= 1,
        "at a run, some hit only where the shooter saw the runner: {said:?}"
    );
    assert!(
        stunned_after_hits >= 2,
        "the server's hits stunned the runner"
    );

    // Held every tick, aimed anywhere: the server fires it no more often
    // than its cooldown lets, whatever the client sends.
    let judged_before = said.server.len();
    let holding = 5.0;
    game.clients[0].press("tag");
    for _ in 0..(holding / netplay::FRAME) as u32 {
        game.step(1);
        read(&mut capture, &shooter_name, &runner_name, &mut said);
    }
    game.clients[0].release("tag");
    for _ in 0..30 {
        game.step(1);
        read(&mut capture, &shooter_name, &runner_name, &mut said);
    }
    let fired = said.server.len() - judged_before;
    let most = (holding / courtyard::TAG_COOLDOWN).ceil() as usize + 1;
    assert!(
        (2..=most).contains(&fired),
        "{fired} tags fired in {holding} s held, at most {most}: {said:?}"
    );
}

/// How many of the shooter's tags the server said hit.
fn server_hits(said: &Said) -> usize {
    said.server
        .values()
        .filter(|verdict| verdict.is_some())
        .count()
}

/// Whether `shooter`'s client draws `runner` within a narrow cone of its
/// camera's forward, −Z: what a player would hold the tag for.
fn ahead(
    client: &fanalor_core::Headless,
    shooter: fanalor_core::net::PeerId,
    runner: fanalor_core::net::PeerId,
) -> bool {
    let world = client.world();
    let (Some(me), Some(them)) = (Net::owned_by(world, shooter), Net::owned_by(world, runner))
    else {
        return false;
    };
    let to = netplay::at(client, them) - netplay::at(client, me);
    to.angle_between(Vec3::NEG_Z) < 0.4
}
