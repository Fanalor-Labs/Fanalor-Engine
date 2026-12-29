//! `tick.close_requested()`: a game whose window closes keeps what it has
//! and says its last word to the server, in one frame more (d170).

use fanalor_core::net::{ChannelId, DisconnectReason, MemoryNetwork, NetConfig, NetEvent, PeerId};
use fanalor_core::{App, Game, Headless, Saves, Tick};
use fanalor_testkit::scratch_root;

const FRAME: f32 = 1.0 / 60.0;

/// Counts its frames, and keeps the count only as its window closes.
#[derive(Default)]
struct Counting {
    frames: u32,
}

impl Game for Counting {
    fn update(&mut self, tick: &mut Tick<'_>) {
        self.frames += 1;
        if tick.close_requested() {
            tick.saves.save("run", &self.frames).expect("saves");
            if tick.net.is_active() {
                tick.net
                    .send(PeerId::SERVER, ChannelId::RELIABLE_ORDERED, b"bye")
                    .expect("sends");
            }
        }
    }
}

#[test]
fn what_a_game_keeps_in_its_last_frame_is_there_the_next_time() {
    let dir = scratch_root();
    let mut session = Headless::new(
        App::default()
            .with_save_dir(&*dir)
            .with_game(Counting::default()),
    );
    session.step(7, FRAME);
    let saves = Saves::in_dir(&*dir);
    assert_eq!(saves.load::<u32>("run").expect("reads"), None);

    assert!(session.request_close());
    session.step(1, FRAME);
    drop(session);
    assert_eq!(saves.load::<u32>("run").expect("reads"), Some(8));
}

#[test]
fn a_message_sent_in_the_last_frame_arrives_before_the_goodbye() {
    let dir = scratch_root();
    let network = MemoryNetwork::new();
    let transport = network.endpoint();
    let address = transport.address();
    let mut server = Headless::new(App::default());
    server.net_mut().host_on(transport, NetConfig::default());
    let mut client = Headless::new(
        App::default()
            .with_save_dir(&*dir)
            .with_game(Counting::default()),
    );
    client
        .net_mut()
        .join_on(network.endpoint(), address, NetConfig::default());
    for _ in 0..240 {
        server.step(1, FRAME);
        client.step(1, FRAME);
        if client.net().local_id().is_some() {
            break;
        }
    }
    assert!(client.net().local_id().is_some(), "never joined");

    assert!(client.request_close());
    client.step(1, FRAME);
    drop(client);

    let (mut heard, mut left) = (None, None);
    for frame in 0..10 {
        server.step(1, FRAME);
        if server.net().received().iter().any(|m| m.bytes == *b"bye") {
            heard = heard.or(Some(frame));
        }
        for event in server.net().events() {
            if let NetEvent::Disconnected { reason, .. } = event {
                left = Some((frame, *reason));
            }
        }
    }
    let heard = heard.expect("the last frame's message was flushed");
    let (left, reason) = left.expect("the goodbye came");
    assert_eq!(reason, DisconnectReason::Closed);
    assert!(heard <= left);
}
