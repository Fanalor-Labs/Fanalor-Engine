//! `tick.net`: two headless games over an in-memory network, the server's
//! side of the link a bad one — one hosts, one joins, the client says hello, the server answers
//! through the tick, and both see who came and went.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use fanalor_core::net::{
    self, ChannelId, Conditioned, DisconnectReason, LinkConditions, MemoryNetwork, NetConfig,
    NetEvent, PeerId,
};
use fanalor_core::{App, Headless, Net};

#[cfg(not(target_arch = "wasm32"))]
#[path = "../../fanalor-net/tests/support/sealing.rs"]
mod sealing;

const FRAME: f32 = 1.0 / 60.0;

#[derive(Default)]
struct Seen {
    events: Vec<NetEvent>,
    messages: Vec<(PeerId, String)>,
}

fn link() -> LinkConditions {
    LinkConditions {
        latency: Duration::from_millis(20),
        jitter: Duration::from_millis(20),
        loss: 0.1,
        duplicate: 0.0,
        bandwidth: 0,
    }
}

#[test]
fn a_hosted_game_and_a_joined_one_talk_through_their_ticks() {
    let network = MemoryNetwork::new();
    let server_transport = Conditioned::new(network.endpoint(), link(), 1);
    let server_addr = server_transport.inner().address();
    // The client's own sends go straight out: its goodbye is not held in a
    // simulated delay the session's end would cut short.
    let client_transport = Conditioned::new(network.endpoint(), LinkConditions::default(), 2);

    let on_server = Rc::new(RefCell::new(Seen::default()));
    let log = on_server.clone();
    let mut server = Headless::new(App::default().with_update(move |tick| {
        let mut seen = log.borrow_mut();
        seen.events.extend(tick.net.events().iter().copied());
        for message in tick.net.take_received() {
            let text: String = message.decode().expect("a string");
            tick.net
                .send_message(
                    message.from,
                    ChannelId::RELIABLE_ORDERED,
                    &format!("hi, {text}"),
                )
                .expect("queues");
            seen.messages.push((message.from, text));
        }
    }));
    server
        .net_mut()
        .host_on(server_transport, NetConfig::default());

    let on_client = Rc::new(RefCell::new(Seen::default()));
    let log = on_client.clone();
    let mut client = Headless::new(App::default().with_update(move |tick| {
        let mut seen = log.borrow_mut();
        // Copied out: the events borrow the session the reply is sent on.
        for event in tick.net.events().to_vec() {
            if event == NetEvent::Connected(PeerId::SERVER) {
                tick.net
                    .send_message(PeerId::SERVER, ChannelId::RELIABLE_ORDERED, "ada")
                    .expect("queues");
            }
        }
        seen.events.extend(tick.net.events().iter().copied());
        for message in tick.net.received() {
            seen.messages
                .push((message.from, message.decode().expect("a string")));
        }
    }));
    client
        .net_mut()
        .join_on(client_transport, server_addr, NetConfig::default());

    for _ in 0..240 {
        server.step(1, FRAME);
        client.step(1, FRAME);
    }
    assert_eq!(client.net().local_id(), Some(PeerId(1)));
    assert!(server.net().is_server() && !client.net().is_server());
    client.net_mut().stop();
    for _ in 0..30 {
        server.step(1, FRAME);
        client.step(1, FRAME);
    }

    let server_seen = on_server.borrow();
    assert_eq!(
        server_seen.events,
        vec![
            NetEvent::Connected(PeerId(1)),
            NetEvent::Disconnected {
                peer: PeerId(1),
                reason: DisconnectReason::Closed
            }
        ]
    );
    assert_eq!(server_seen.messages, vec![(PeerId(1), "ada".to_owned())]);
    let client_seen = on_client.borrow();
    assert_eq!(
        client_seen.events,
        vec![
            NetEvent::Connected(PeerId::SERVER),
            NetEvent::Disconnected {
                peer: PeerId::SERVER,
                reason: DisconnectReason::Left
            }
        ],
        "the client hears its own goodbye before the session goes"
    );
    assert_eq!(
        client_seen.messages,
        vec![(PeerId::SERVER, "hi, ada".to_owned())]
    );
    assert!(!client.net().is_active(), "and then it is gone");
}

/// A game that hosts and plays — a listen server — on real sockets: its
/// own player joins first, as `PeerId::SERVER`, then a client joining by
/// address; stopping the session ends both.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_listen_server_s_own_player_joins_like_any_other() {
    use fanalor_core::net::{Address, HostOptions};

    let joins = Rc::new(RefCell::new(Vec::new()));
    let log = joins.clone();
    let mut host = Headless::new(App::default().with_update(move |tick| {
        log.borrow_mut().extend(tick.net.events().iter().copied());
    }));
    let options = HostOptions::default()
        .with_bind([127, 0, 0, 1].into())
        .with_udp_port(Some(0))
        .with_websocket_port(Some(0))
        .with_listen(true);
    host.net_mut().host(&options).expect("the ports open");
    let addrs = host.net().endpoint().expect("hosting").local_addrs();
    let Some(Address::Udp(udp)) = addrs.iter().find(|a| matches!(a, Address::Udp(_))).copied()
    else {
        panic!("a UDP address in {addrs:?}");
    };
    assert!(addrs.iter().any(|a| matches!(a, Address::WebSocket(_))));

    let mut client = Headless::new(App::default());
    client
        .net_mut()
        .join(&format!("udp://{udp}"), NetConfig::default())
        .expect("a server address");
    for _ in 0..200 {
        host.step(1, FRAME);
        client.step(1, FRAME);
        std::thread::sleep(Duration::from_millis(1));
        if host.net().players().len() == 2 && client.net().local_id().is_some() {
            break;
        }
    }
    assert!(host.net().is_listen_server());
    assert_eq!(host.net().players(), vec![PeerId::SERVER, PeerId(1)]);
    assert_eq!(client.net().players(), vec![PeerId(1)]);
    // Hosted as a game hosts: its own player is the host, to it.
    assert_eq!(host.net().who(PeerId::SERVER), "the host");
    assert_eq!(client.net().who(PeerId::SERVER), "the server");
    assert_eq!(host.net().who(PeerId(1)), "peer 1");

    host.net_mut().stop();
    host.step(1, FRAME);
    assert_eq!(
        *joins.borrow(),
        vec![
            NetEvent::Connected(PeerId::SERVER),
            NetEvent::Connected(PeerId(1)),
            NetEvent::Disconnected {
                peer: PeerId::SERVER,
                reason: DisconnectReason::Left
            },
            NetEvent::Disconnected {
                peer: PeerId(1),
                reason: DisconnectReason::Left
            },
        ]
    );
    let mut told = Vec::new();
    for _ in 0..50 {
        client.step(1, FRAME);
        told.extend(client.net().events().iter().copied());
        std::thread::sleep(Duration::from_millis(1));
        if !told.is_empty() {
            break;
        }
    }
    assert_eq!(
        told,
        vec![NetEvent::Disconnected {
            peer: PeerId::SERVER,
            reason: DisconnectReason::Shutdown
        }]
    );
}

/// A listen server and the client that joins it, made with one configuration
/// whose wrapper is told which end each is: they talk through it, and the
/// host's own player joins as it does without one.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_listen_server_and_its_client_wrap_their_own_ends() {
    use fanalor_core::net::{Address, HostOptions, SessionRole};

    let log = sealing::Log::default();
    let config = NetConfig::default().with_wrapper(log.wrapper());
    let mut host = Headless::new(App::default());
    let options = HostOptions::default()
        .with_bind([127, 0, 0, 1].into())
        .with_udp_port(Some(0))
        .with_websocket_port(None)
        .with_listen(true)
        .with_config(config.clone());
    host.net_mut().host(&options).expect("the port opens");
    let Some(Address::Udp(udp)) = host.net().endpoint().and_then(|e| e.local_addr()) else {
        panic!("a UDP address, through the wrapper");
    };
    let mut client = Headless::new(App::default());
    client
        .net_mut()
        .join(&format!("udp://{udp}"), config)
        .expect("a server address");
    for _ in 0..2_000 {
        host.step(1, FRAME);
        client.step(1, FRAME);
        std::thread::sleep(Duration::from_millis(1));
        if host.net().players().len() == 2 && client.net().local_id().is_some() {
            break;
        }
    }

    assert_eq!(host.net().players(), [PeerId::SERVER, PeerId(1)]);
    assert_eq!(client.net().local_id(), Some(PeerId(1)));
    let seen = log.seen();
    let server = Address::Udp(udp);
    assert_eq!(
        seen.roles,
        [SessionRole::Server, SessionRole::Client { server }]
    );
    assert!(seen.opened > 0 && seen.refused == 0, "{seen:?}");
}

/// A session on a transport the LAN has no address for — a relay's, one in
/// memory — answers probes when asked to, and says that nobody can join from
/// the list; one on a port says nothing of it.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_listing_nobody_can_join_is_warned_of() {
    use fanalor_core::logging::{capture, init_captured};
    use fanalor_core::net::{Advertise, HostOptions, Transport, UdpTransport};

    init_captured();
    let warned = |transport: Box<dyn Transport>| {
        let mut log = capture();
        let mut net = Net::default();
        let options = HostOptions::default()
            .with_bind([127, 0, 0, 1].into())
            .with_discovery(Some(Advertise::default().with_port(0)));
        net.host_transport(transport, &options).expect("hosts");
        assert!(net.discovery_addr().is_some(), "answering either way");
        // No other test here advertises, so the lines are this one's.
        let lines = log.drain();
        lines
            .iter()
            .filter(|line| line.message.contains("nobody can join"))
            .count()
    };
    assert_eq!(warned(Box::new(MemoryNetwork::new().endpoint())), 1);
    let udp = UdpTransport::bind("127.0.0.1:0").expect("binds");
    assert_eq!(warned(Box::new(udp)), 0);
}

/// `Net::who`: the server's id named as each end's session sees it —
/// alone the player, on a listen server the host, on a dedicated server
/// and to a client the server — and a client by its number on every end.
#[test]
fn a_peer_is_named_as_the_session_sees_it() {
    let network = MemoryNetwork::new();
    let mut net = Net::default();
    assert_eq!(net.who(PeerId::SERVER), "the player");
    assert_eq!(net.who(PeerId(2)), "peer 2");

    let hosting = network.endpoint();
    let host_address = hosting.address();
    net.host_on(hosting, NetConfig::default());
    assert_eq!(net.who(PeerId::SERVER), "the server", "dedicated");
    net.endpoint_mut().expect("hosting").set_host_plays(true);
    assert!(net.is_listen_server());
    assert_eq!(net.who(PeerId::SERVER), "the host");
    assert_eq!(net.who(PeerId(1)), "peer 1");

    let mut client = Net::default();
    client.join_on(network.endpoint(), host_address, NetConfig::default());
    assert_eq!(client.who(PeerId::SERVER), "the server");
    assert_eq!(client.who(PeerId(3)), "peer 3");
    // Even if asked to play, a client's server is still the server.
    client.endpoint_mut().expect("joining").set_host_plays(true);
    assert_eq!(client.who(PeerId::SERVER), "the server");

    // A listen server's own player, joining and leaving — the host turned
    // dedicated, turned on and off within one frame, or the session
    // stopped — is the host's, in the frame each is delivered; a frame
    // after a leave the server is the server again, and the session gone,
    // the game is alone.
    let named = Rc::new(RefCell::new(Vec::new()));
    let log = named.clone();
    let mut ended = Headless::new(App::default().with_update(move |tick| {
        for event in tick.net.events() {
            let (NetEvent::Connected(peer) | NetEvent::Disconnected { peer, .. }) = event;
            log.borrow_mut().push(tick.net.who(*peer));
        }
    }));
    ended
        .net_mut()
        .host_on(network.endpoint(), NetConfig::default());
    let plays = |game: &mut Headless, plays: bool| {
        game.net_mut()
            .endpoint_mut()
            .expect("hosting")
            .set_host_plays(plays);
    };
    let server = |game: &Headless| game.net().who(PeerId::SERVER);
    plays(&mut ended, true);
    ended.step(1, FRAME);
    assert_eq!(server(&ended), "the host", "it plays");
    plays(&mut ended, false);
    assert_eq!(server(&ended), "the host", "its leave not yet delivered");
    ended.step(1, FRAME);
    assert_eq!(
        server(&ended),
        "the host",
        "the frame its leave is delivered"
    );
    ended.step(1, FRAME);
    assert_eq!(server(&ended), "the server", "a frame after");
    ended.step(1, FRAME);
    assert_eq!(server(&ended), "the server");
    plays(&mut ended, true);
    plays(&mut ended, false);
    ended.step(1, FRAME);
    assert_eq!(server(&ended), "the host", "joined and left in one frame");
    ended.step(1, FRAME);
    assert_eq!(server(&ended), "the server");
    plays(&mut ended, true);
    ended.step(1, FRAME);
    ended.net_mut().stop();
    ended.step(1, FRAME);
    // Joined, left; joined and left in one frame; joined, stopped.
    assert_eq!(*named.borrow(), ["the host"; 6]);
    assert!(!ended.net().is_active());
    assert_eq!(server(&ended), "the player");
}
