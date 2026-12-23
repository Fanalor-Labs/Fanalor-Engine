//! `tick.quit()`: a game that asks to quit is answered after the frame, and
//! ends the way a closed window ends it — dropped, its network session
//! telling the server it left (d162).

use fanalor_core::net::{DisconnectReason, MemoryNetwork, NetConfig, NetEvent, PeerId};
use fanalor_core::{App, Headless};

const FRAME: f32 = 1.0 / 60.0;

#[test]
fn a_client_that_quits_leaves_its_server_when_it_ends() {
    let network = MemoryNetwork::new();
    let server_transport = network.endpoint();
    let server_addr = server_transport.address();
    let mut server = Headless::new(App::default());
    server
        .net_mut()
        .host_on(server_transport, NetConfig::default());

    // The client's "Leave the game", pressed once it is in: asked twice in
    // the frame, which is one request.
    let mut client = Headless::new(App::default().with_update(|tick| {
        if tick
            .net
            .events()
            .contains(&NetEvent::Connected(PeerId::SERVER))
        {
            tick.quit();
            tick.quit();
        }
    }));
    client
        .net_mut()
        .join_on(network.endpoint(), server_addr, NetConfig::default());

    let mut frames = 0;
    while !client.quit_requested() {
        assert!(frames < 240, "the client never joined");
        server.step(1, FRAME);
        client.step(1, FRAME);
        frames += 1;
    }
    let joined = client.net().local_id().expect("in the session");
    // Headless, the frames go on while the caller steps them: the request
    // is the caller's to carry out.
    client.step(2, FRAME);
    assert!(client.quit_requested() && client.net().is_active());

    // What the window's loop does once the frame is over: the app goes.
    drop(client);
    let mut left = None;
    for _ in 0..10 {
        server.step(1, FRAME);
        left = left.or_else(|| {
            server.net().events().iter().find_map(|event| match event {
                NetEvent::Disconnected { peer, reason } if *peer == joined => Some(*reason),
                _ => None,
            })
        });
    }
    assert_eq!(
        left,
        Some(DisconnectReason::Closed),
        "told, not timed out: the goodbye went with it"
    );
}
