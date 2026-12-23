//! A dedicated server whose game asks to quit (`tick.quit()`, d162): its
//! run stops after that tick, and its shut-down tells the client.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use fanalor_core::net::{
    self, Address, DisconnectReason, HostOptions, NetConfig, NetEvent, PeerId,
};
use fanalor_core::App;
use fanalor_server::{Server, ServerOptions};

fn loopback() -> ServerOptions {
    let mut options = ServerOptions::default();
    options.host = HostOptions::default()
        .with_bind([127, 0, 0, 1].into())
        .with_udp_port(Some(0))
        .with_websocket_port(None);
    options.tick_rate = 60;
    options.lobby = None;
    options
}

#[test]
fn the_game_s_quit_stops_the_run_and_the_shut_down_tells_the_client() {
    let leave = Rc::new(Cell::new(false));
    let asked = leave.clone();
    let game = App::default().with_update(move |tick| {
        if asked.get() {
            tick.quit();
        }
    });
    let mut server = Server::new(game, &loopback()).expect("hosts");
    let Some(Address::Udp(at)) = server.addresses().first().copied() else {
        panic!("a UDP address: {:?}", server.addresses());
    };
    let mut client = net::join(&format!("udp://{at}"), NetConfig::default()).expect("dials");
    let start = Instant::now();
    let mut seen = Vec::new();
    let mut pump = |server: &mut Server, seen: &mut Vec<NetEvent>| {
        server.tick();
        client.update(start.elapsed());
        seen.extend(client.events().iter().copied());
    };
    while server.clients().is_empty() {
        assert!(start.elapsed() < Duration::from_secs(5), "never joined");
        pump(&mut server, &mut seen);
        std::thread::sleep(Duration::from_millis(2));
    }

    // Left alone it would run on for a minute; the game asks at its next
    // tick, and that tick is the last.
    leave.set(true);
    let before = server.ticks();
    let ran = Instant::now();
    server.run(|_| ran.elapsed() < Duration::from_secs(60));
    assert_eq!(
        server.ticks(),
        before + 1,
        "stopped after the tick it asked in"
    );
    assert!(server.headless().quit_requested());
    assert_eq!(server.clients().len(), 1, "still hosting until shut down");

    server.shut_down();
    let ended = NetEvent::Disconnected {
        peer: PeerId::SERVER,
        reason: DisconnectReason::Shutdown,
    };
    while !seen.contains(&ended) {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "the client saw {seen:?}"
        );
        client.update(start.elapsed());
        seen.extend(client.events().iter().copied());
        std::thread::sleep(Duration::from_millis(2));
    }
}
