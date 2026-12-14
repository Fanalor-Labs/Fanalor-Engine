//! Stage 174: the level collides by its own node names, on a dedicated
//! server too. `courtyard-server` as its own process and two headless
//! bots joined to it play for a minute of wall clock: no player, as either
//! client sees it, is ever below y = −1 (the floor is y = 0), and the
//! server says no collider "does not collide".
//!
//! A minute long, so `#[ignore]`d: run by hand with
//! `cargo test -p courtyard --test level -- --ignored`.

use std::time::{Duration, Instant};

use courtyard::Player;
use fanalor_scene::Transform3D;

#[path = "support/server.rs"]
mod server;

/// How long the match is played.
const PLAYED: Duration = Duration::from_secs(60);

#[test]
#[ignore = "a minute of wall clock; run by hand"]
fn acceptance_3_two_bots_on_the_server_stay_on_the_level_for_a_minute() {
    let (server, port, _) = server::start_server();
    let mut clients = [server::client(port), server::client(port)];

    // The lowest any player stood, as each client saw it, and how many
    // player positions were looked at.
    let mut lowest = f32::INFINITY;
    let mut seen = 0usize;
    let start = Instant::now();
    let mut last = Instant::now();
    while start.elapsed() < PLAYED {
        std::thread::sleep(Duration::from_millis(8));
        let delta = last.elapsed().as_secs_f32();
        last = Instant::now();
        for client in &mut clients {
            client.step(1, delta);
            let world = client.world();
            for (entity, _) in world.query::<Player>() {
                if let Some(at) = world.get::<Transform3D>(entity) {
                    lowest = lowest.min(at.translation.y);
                    seen += 1;
                }
            }
        }
    }

    let log = server.log();
    assert!(log.contains("the match starts with 2 players"), "{log}");
    assert!(seen > 1000, "player positions seen: {seen}");
    assert!(lowest > -1.0, "a player fell to y = {lowest}\n{log}");
    assert_eq!(log.matches("does not collide").count(), 0, "{log}");
    eprintln!(
        "lowest player y {lowest}, {seen} positions, {} gems taken, {} tags\n",
        log.matches("gem taken").count(),
        log.matches("'s tag").count()
    );
}
