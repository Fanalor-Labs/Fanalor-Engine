//! Sessions through a transport of a game's own that adds 30 bytes to every
//! datagram (issue #269), over the in-memory network and real sockets: every
//! message arrives, no packet is too large, and a relay between the two ends
//! sees nothing that is not sealed. Then the limit itself: ends that
//! disagree, and answers that make no sense.
#![cfg(not(target_arch = "wasm32"))]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use fanalor_net as net;
use fanalor_net::{
    host, host_on, join, Address, ChannelId, Conditioned, Datagram, Endpoint, HostOptions,
    LinkConditions, MemoryNetwork, MultiTransport, NetConfig, NetEvent, PeerId, SessionError,
    SessionRole, Transport, TransportError, UdpTransport, WrapContext, MAX_DATAGRAM, MIN_DATAGRAM,
};

#[path = "support/relay.rs"]
mod relay;
#[path = "support/sealing.rs"]
mod sealing;

use relay::Relay;
use sealing::{Log, MAX_DROPPED, OVERHEAD};

const TICK: Duration = Duration::from_millis(16);

/// What fills packets to the brim: a message of several fragments beside
/// many short ones, on every channel.
fn load(tick: usize) -> Vec<(ChannelId, Vec<u8>)> {
    let mut out = vec![
        (ChannelId::RELIABLE_ORDERED, vec![tick as u8; 5_000]),
        (ChannelId::UNRELIABLE_SEQUENCED, vec![tick as u8; 2_100]),
    ];
    for i in 0..40 {
        out.push((
            ChannelId::RELIABLE_UNORDERED,
            vec![(tick + i) as u8; 7 + i * 3],
        ));
    }
    out
}

/// Joins `client` to `server`, sends ten ticks of [`load`] each way and
/// answers once every reliable message is in; `between` runs every step.
fn exchange(
    server: &mut Endpoint,
    client: &mut Endpoint,
    wait: Duration,
    mut between: impl FnMut(),
) {
    const TICKS: usize = 10;
    let expected: Vec<Vec<u8>> = {
        let mut all: Vec<_> = (0..TICKS)
            .flat_map(load)
            .filter(|(channel, _)| *channel != ChannelId::UNRELIABLE_SEQUENCED)
            .map(|(_, bytes)| bytes)
            .collect();
        all.sort();
        all
    };
    let mut got = [Vec::new(), Vec::new()];
    let mut sequenced = [0, 0];
    let mut sent = 0;
    for step in 1..2_000u32 {
        let now = TICK * step;
        server.receive(now);
        between();
        client.receive(now);
        for (end, endpoint) in [&mut *server, &mut *client].into_iter().enumerate() {
            for message in endpoint.take_messages() {
                if message.channel == ChannelId::UNRELIABLE_SEQUENCED {
                    assert_eq!(message.bytes.len(), 2_100);
                    sequenced[end] += 1;
                } else {
                    got[end].push(message.bytes);
                }
            }
        }
        if sent < TICKS && client.is_connected(PeerId::SERVER) && server.peer_count() == 1 {
            for (channel, bytes) in load(sent) {
                server.send(PeerId(1), channel, &bytes).expect("queues");
                client
                    .send(PeerId::SERVER, channel, &bytes)
                    .expect("queues");
            }
            sent += 1;
        }
        server.flush(now);
        between();
        client.flush(now);
        between();
        if got.iter().all(|g| g.len() >= expected.len()) {
            break;
        }
        std::thread::sleep(wait);
    }
    for (end, mut got) in got.into_iter().enumerate() {
        got.sort();
        assert!(got == expected, "end {end} has {} messages", got.len());
        assert!(sequenced[end] > 0, "end {end} heard nothing sequenced");
    }
}

fn assert_filled_and_sealed(log: &Log, passed: &[relay::Passed]) {
    let seen = log.seen();
    assert_eq!(seen.too_large, 0, "{seen:?}");
    assert_eq!(seen.refused, 0, "{seen:?}");
    // The packets are filled to what is left, not to some lower guess.
    assert!(seen.longest > MAX_DATAGRAM - 30, "{seen:?}");
    assert!(seen.longest <= MAX_DATAGRAM, "{seen:?}");
    assert!(passed.len() as u64 >= seen.sent / 2, "the relay saw it all");
    assert!(passed.iter().all(|p| p.sealed), "all sealed");
    assert!(passed.iter().all(|p| p.len <= MAX_DATAGRAM));
}

#[test]
fn a_wrapped_session_loses_nothing_over_the_memory_network() {
    assert_eq!(OVERHEAD, 30, "the issue's");
    let network = MemoryNetwork::new();
    let transport = network.endpoint();
    let mut relay = Relay::new(network.endpoint(), network.endpoint(), transport.address());
    let door = relay.door().address();
    let log = Log::default();
    let config = NetConfig::default().with_wrapper(log.wrapper());
    let mut server = Endpoint::server(transport, config.clone());
    let mut client = Endpoint::client(network.endpoint(), door, config);

    exchange(&mut server, &mut client, Duration::ZERO, || relay.pump());

    assert_filled_and_sealed(&log, &relay.passed);
    assert_eq!(
        log.seen().roles,
        [SessionRole::Server, SessionRole::Client { server: door }]
    );
}

fn loopback(config: NetConfig) -> HostOptions {
    HostOptions::default()
        .with_bind([127, 0, 0, 1].into())
        .with_udp_port(Some(0))
        .with_websocket_port(Some(0))
        .with_config(config)
}

#[test]
fn a_wrapped_session_loses_nothing_over_udp() {
    let log = Log::default();
    let config = NetConfig::default().with_wrapper(log.wrapper());
    let mut server = host(&loopback(config.clone())).expect("hosts");
    let addresses = server.local_addrs();
    assert_eq!(addresses.len(), 2, "both kinds, through the wrapper");
    let bind = || UdpTransport::bind("127.0.0.1:0").expect("binds");
    let mut relay = Relay::new(bind(), bind(), addresses[0]);
    let door = relay.door().local_socket();
    let mut client = join(&format!("udp://{door}"), config).expect("dials");

    let wait = Duration::from_millis(1);
    exchange(&mut server, &mut client, wait, || relay.pump());

    assert_filled_and_sealed(&log, &relay.passed);
    // Once for the server's two sockets together, and once for the client,
    // told the address it dialled.
    let server = Address::Udp(door);
    assert_eq!(
        log.seen().roles,
        [SessionRole::Server, SessionRole::Client { server }]
    );
}

/// The wrapper knows which end it is, so an end can tell its own datagrams
/// from its peer's: one reflected at the server that sent it is dropped.
#[test]
fn a_datagram_sent_back_at_its_sender_is_refused() {
    let network = MemoryNetwork::new();
    let transport = network.endpoint();
    let address = transport.address();
    let mut mirror = network.endpoint();
    let log = Log::default();
    let seal = log.wrapper();
    let mut server = seal(Box::new(transport), &WrapContext::server());
    server.send(mirror.address(), b"challenge").expect("sends");
    let sealed = mirror.recv().expect("reads").expect("arrived").payload;
    mirror.send(address, &sealed).expect("sends");

    assert_eq!(server.recv().expect("reads"), None);
    assert_eq!(log.seen().refused, 1);
}

#[test]
fn a_wrapped_session_loses_nothing_over_a_websocket() {
    let log = Log::default();
    let config = NetConfig::default().with_wrapper(log.wrapper());
    let mut server = host(&loopback(config.clone())).expect("hosts");
    let Some(Address::WebSocket(at)) = server.local_addrs().get(1).copied() else {
        panic!("a WebSocket address: {:?}", server.local_addrs());
    };
    let mut client = join(&format!("ws://{at}"), config).expect("dials");

    let wait = Duration::from_millis(1);
    exchange(&mut server, &mut client, wait, || {});

    let seen = log.seen();
    assert_eq!((seen.too_large, seen.refused), (0, 0), "{seen:?}");
    // No relay reads this one: the wrapper's own count says it carried it.
    assert!(
        seen.opened > 0 && seen.longest > MAX_DATAGRAM - 30,
        "{seen:?}"
    );
    let server = Address::WebSocket(at);
    assert_eq!(
        seen.roles,
        [SessionRole::Server, SessionRole::Client { server }]
    );
}

/// Junk, `left` of it, as fast as it is read.
struct Flood {
    left: Arc<AtomicUsize>,
}

impl Transport for Flood {
    fn send(&mut self, _: Address, _: &[u8]) -> Result<(), TransportError> {
        Ok(())
    }

    fn recv(&mut self) -> Result<Option<Datagram>, TransportError> {
        let left = self.left.load(Ordering::Relaxed);
        Ok((left > 0).then(|| {
            self.left.store(left - 1, Ordering::Relaxed);
            Datagram {
                from: Address::Memory(7),
                payload: vec![6; 64],
            }
        }))
    }

    fn reaches(&self, _: Address) -> bool {
        true
    }

    fn local_addr(&self) -> Option<Address> {
        None
    }
}

/// A wrapper drops what it cannot open where the endpoint does not see it,
/// so its own bound is the only one: a receive reads that much junk, and
/// the next one as much again.
#[test]
fn a_flood_of_junk_cannot_hold_a_wrapped_receive() {
    const JUNK: usize = 1_000_000;
    let left = Arc::new(AtomicUsize::new(JUNK));
    let log = Log::default();
    let config = NetConfig::default().with_wrapper(log.wrapper());
    let mut server = Endpoint::server(Flood { left: left.clone() }, config);
    for tick in 1..=3u32 {
        server.receive(TICK * tick);
        let read = JUNK - left.load(Ordering::Relaxed);
        assert_eq!(read, MAX_DROPPED * tick as usize, "after {tick} receives");
    }
}

/// And under a flood short of the bound the session it is aimed at goes on.
#[test]
fn a_wrapped_session_carries_on_through_junk() {
    let network = MemoryNetwork::new();
    let transport = network.endpoint();
    let address = transport.address();
    let log = Log::default();
    let config = NetConfig::default().with_wrapper(log.wrapper());
    let mut server = Endpoint::server(transport, config.clone());
    let mut client = Endpoint::client(network.endpoint(), address, config);
    let mut stranger = network.endpoint();
    exchange(&mut server, &mut client, Duration::ZERO, || {
        for _ in 0..MAX_DROPPED / 8 {
            stranger.send(address, &[6; 64]).expect("sends");
        }
    });
    let seen = log.seen();
    assert!(seen.refused as usize > MAX_DROPPED, "{seen:?}");
}

/// The port of a wrapped host never answers in the clear, from its first
/// moment: a plain client's requests, one already waiting when the host
/// first reads, bring nothing back.
#[test]
fn a_wrapped_host_says_nothing_to_a_clear_client() {
    let log = Log::default();
    let config = NetConfig::default().with_wrapper(log.wrapper());
    let mut server = host(&loopback(config)).expect("hosts");
    let Address::Udp(at) = server.local_addrs()[0] else {
        panic!("a UDP address first");
    };
    let spy = std::net::UdpSocket::bind("127.0.0.1:0").expect("binds");
    spy.set_read_timeout(Some(Duration::from_millis(100)))
        .expect("sets");
    // A request as a plain client writes it, for this very fingerprint.
    let mut request = vec![1];
    request.extend(net::PROTOCOL_VERSION.to_le_bytes());
    request.extend(NetConfig::default().fingerprint().to_le_bytes());
    request.resize(64, 0);
    spy.send_to(&request, at).expect("sends");

    let start = Instant::now();
    while log.seen().refused == 0 {
        assert!(start.elapsed() < Duration::from_secs(5), "never arrived");
        server.update(start.elapsed());
        std::thread::sleep(Duration::from_millis(1));
    }
    server.update(start.elapsed());

    assert_eq!(log.seen().sent, 0);
    assert!(spy.recv_from(&mut [0; 2000]).is_err(), "no answer");
}

/// A transport that carries `max` bytes, says so, and holds the connection
/// to it.
struct Narrow<T> {
    inner: T,
    says: usize,
    takes: usize,
}

impl<T> Narrow<T> {
    fn new(inner: T, max: usize) -> Self {
        Self {
            inner,
            says: max,
            takes: max,
        }
    }
}

impl<T: Transport> Transport for Narrow<T> {
    fn send(&mut self, to: Address, payload: &[u8]) -> Result<(), TransportError> {
        assert!(payload.len() <= self.takes, "{} bytes", payload.len());
        self.inner.send(to, payload)
    }

    fn recv(&mut self) -> Result<Option<Datagram>, TransportError> {
        self.inner.recv()
    }

    fn reaches(&self, to: Address) -> bool {
        self.inner.reaches(to)
    }

    fn local_addr(&self) -> Option<Address> {
        self.inner.local_addr()
    }

    fn max_payload(&self) -> usize {
        self.says
    }
}

/// Ends that carry different sizes understand each other, whichever is the
/// smaller, down to the smallest a session can have: a packet says nothing
/// of the limit it was filled to. The full-size end here is what every
/// 0.6.0–0.6.2 build is.
#[test]
fn ends_of_different_limits_interoperate() {
    for (server_max, client_max) in [
        (MAX_DATAGRAM, MAX_DATAGRAM - 30),
        (MAX_DATAGRAM - 30, MAX_DATAGRAM),
        (MAX_DATAGRAM, MIN_DATAGRAM),
        (MIN_DATAGRAM, MAX_DATAGRAM),
        (MIN_DATAGRAM, MIN_DATAGRAM + 1),
    ] {
        let network = MemoryNetwork::new();
        let transport = network.endpoint();
        let address = transport.address();
        let config = NetConfig::default();
        let mut server = Endpoint::server(Narrow::new(transport, server_max), config.clone());
        let mut client =
            Endpoint::client(Narrow::new(network.endpoint(), client_max), address, config);
        exchange(&mut server, &mut client, Duration::ZERO, || {});
    }
}

/// Every wrapper of the engine's passes the limit on: a session through all
/// of them at once is held to the innermost's.
#[test]
fn the_engine_s_wrappers_forward_the_limit() {
    let network = MemoryNetwork::new();
    let narrow = || Narrow::new(network.endpoint(), 1100);
    assert_eq!(network.endpoint().max_payload(), MAX_DATAGRAM);
    let boxed: Box<dyn Transport> = Box::new(narrow());
    assert_eq!(Transport::max_payload(&boxed), 1100);
    let conditioned = Conditioned::new(narrow(), LinkConditions::default(), 1);
    assert_eq!(conditioned.max_payload(), 1100);
    // Several: the smallest, wherever it is; none: the most there is.
    let multi = MultiTransport::new()
        .with(network.endpoint())
        .with(narrow());
    assert_eq!(multi.max_payload(), 1100);
    let multi = MultiTransport::new()
        .with(narrow())
        .with(network.endpoint());
    assert_eq!(multi.max_payload(), 1100);
    assert_eq!(MultiTransport::new().max_payload(), MAX_DATAGRAM);

    let transport = narrow();
    let address = transport.local_addr().expect("one");
    let link = Conditioned::new(transport, LinkConditions::default(), 1);
    let several = MultiTransport::new().with(link);
    let mut server = Endpoint::server(several, NetConfig::default());
    let mut client = Endpoint::client(narrow(), address, NetConfig::default());
    exchange(&mut server, &mut client, Duration::ZERO, || {});
}

/// More than any peer reads counts as the most one does.
#[test]
fn a_limit_over_the_most_is_the_most() {
    let network = MemoryNetwork::new();
    let transport = network.endpoint();
    let address = transport.address();
    let boast = |inner| Narrow {
        inner,
        says: usize::MAX,
        takes: MAX_DATAGRAM,
    };
    let mut server = Endpoint::server(boast(transport), NetConfig::default());
    let mut client = Endpoint::client(boast(network.endpoint()), address, NetConfig::default());
    exchange(&mut server, &mut client, Duration::ZERO, || {});
}

/// Less than a session needs is refused by name where there is someone to
/// tell, and is no panic where there is not.
#[test]
fn a_limit_too_small_for_a_session_is_refused() {
    let says = |max: usize| {
        NetConfig::default().with_wrapper(move |inner, _| {
            Box::new(Narrow {
                inner,
                says: max,
                takes: MIN_DATAGRAM,
            })
        })
    };
    for max in [0, 1, 17, MIN_DATAGRAM - 1] {
        let refused = [
            host(&loopback(says(max))).map(drop),
            join("udp://127.0.0.1:9", says(max)).map(drop),
            host_on(MemoryNetwork::new().endpoint(), &loopback(says(max))).map(drop),
        ];
        for result in refused {
            let error = result.expect_err("too small");
            assert!(matches!(error, SessionError::PayloadTooSmall(m) if m == max));
            assert!(error.to_string().contains("1050"), "{error}");
        }

        // By hand: filled to the least, which this transport does take.
        let network = MemoryNetwork::new();
        let transport = network.endpoint();
        let address = transport.address();
        let mut server = Endpoint::server(transport, says(max));
        let mut client = Endpoint::client(network.endpoint(), address, says(max));
        exchange(&mut server, &mut client, Duration::ZERO, || {});
    }
    host(&loopback(says(MIN_DATAGRAM))).expect("just enough");
}

/// The rest of the options hold on a transport made by hand.
#[test]
fn a_host_on_a_made_transport_plays_when_asked() {
    let transport = MemoryNetwork::new().endpoint();
    let options = HostOptions::default().with_listen(true);
    let mut server = host_on(transport, &options).expect("hosts");
    server.receive(TICK);
    assert_eq!(server.events(), [NetEvent::Connected(PeerId::SERVER)]);
}
