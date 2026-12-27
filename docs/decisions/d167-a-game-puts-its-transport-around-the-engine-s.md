# A game puts its transport around the engine's sockets, and says how much it carries

Issue #269, from a game that encrypts what its client and server say to
each other with a `Transport` of its own around the engine's (d125).
`Net::host_on` and `join_on` take such a transport, but the dedicated
server opened its own sockets, so the game copied `cli::main` and
`Server::run`; and the connection filled every packet to `MAX_DATAGRAM`,
so a transport that adds 30 bytes had no room for them. A packet that did
not fit was refused, packed the same way again and refused again: its
messages never arrived, and the log said so at `debug` only. A patch
(0.6.3): every change is additive, and the wire is unchanged.

## The wrapper is part of the session's configuration

- **`NetConfig::wrapper`**, an `Option<TransportWrapper>`: a shared
  function, `(Box<dyn Transport>, &WrapContext) -> Box<dyn Transport>`,
  set with `with_wrapper(seal)`. `Endpoint::new`, which every session
  passes through, runs it on the transport it was given before it reads or
  sends a datagram. The engine still opens the sockets, so the ports, UDP beside
  WebSockets, port `0`, the printed addresses, `--port-file` and the LAN
  probes' answers are as they were, and no port answers a datagram in the
  clear for a moment first: one that arrived before the wrapper existed is
  read through it.
- **It is told which end it is.** `WrapContext::role` is
  `SessionRole::Server` or `Client { server }`, the address dialled. The
  ends of an encrypted session are not alike: one holds the private key,
  the other pins the public one, and the two directions must not share a
  nonce. The lobby screen hosts and joins with one configuration, so the
  function could not know from where it was set. The context is
  `#[non_exhaustive]` and not a bare role, because the function's
  signature is kept from 0.6.3 on and what it is told may have to grow.
- **Datagrams, not streams.** A WebSocket's TCP connect, its HTTP upgrade
  and its framing are below the wrapper and in the clear, and
  `join("ws://…")` starts them as the transport is made, before it is
  wrapped and before its `max_payload` is asked. Making the transport
  lazily, to ask first, would buy nothing: a wrapper only exists around a
  transport, and what the upgrade shows — that a WebSocket opens to this
  port — `wss://` hides and a datagram layer cannot.
- **Why there, and not a second function for each door.** `NetConfig` is
  the one value all of them already take: `host`, `join`, `host_on`,
  `join_on`, `ServerOptions::host`, the command line's `Args`, the lobby
  screen (which hosts *and* joins with one `HostOptions::config`). A
  `host_with(options, wrap)` beside each would be six new functions and a
  door forgotten, which here is a session in the clear. Unity keeps its
  layers in the `NetworkSettings` a `NetworkDriver` is created with, and
  Unreal its `PacketHandler` components in the net driver's configuration,
  for both ends alike; Godot instead gives each peer class a call of its
  own (`dtls_server_setup`), and Bevy's networking crates a transport
  resource per backend, which suits an engine that does not open the
  sockets for the game.
- **A type and not a bare closure**: the options are `Clone`, `PartialEq`,
  `Debug`, `Send`, `Sync` and unwind-safe, and a patch may take none of
  those away. `TransportWrapper` is an `Arc` of the function — equal to
  its clones only — that is all six. The function is `Fn`, not `FnOnce`: a
  configuration makes more than one session.
- **Not in the fingerprint.** It is a function; there is nothing to hash,
  and a peer that wraps differently cannot read the handshake that would
  tell it so. It times out, as with the wrong port. A game that wants to
  say "wrong version" does so in its own layer. A game changes nothing for
  its players on 0.6.2 by updating: with the same wrapper, or none, both
  ends still agree.
- **The link simulator stays outside**: `Conditioned` given to `host_on`
  is underneath the wrapper, so what it loses and delays is what a real
  link would, sealed.
- **LAN discovery is not wrapped.** It is another socket, answering
  strangers who cannot have a key yet, with everything an `Advert` holds:
  the name, the game's id, the players and the most, whether the match has
  begun, both ports and the session's fingerprint. `cli::main` has it on
  unless told `--discovery off`. A list calls a server that wraps
  otherwise compatible, since the fingerprint cannot tell.

**A transport already made** — a relay's, an in-memory one — has
`Server::new_on` and `open_on`, `fanalor_net::host_on` and
`tick.net.host_transport`: the options without the ports. `Net::host_on`
takes only a `NetConfig`, so a server on it would have had no answer to
LAN probes. The command line has none of these: its flags name ports. A
wrapper there may add a transport beside the ports
(`MultiTransport::new().with(inner).with(relay)`). Advertised without a
UDP or a WebSocket address, such a session is listed with nothing to join
it on, and a warning says so.

## What a wrapper drops, it bounds

`Endpoint::receive` reads 16 384 datagrams at most, and counts those it is
handed. A wrapper that drops junk in a loop inside its `recv` hides it
from that count: a million junk datagrams held one receive for over a
second. The engine cannot bound a loop it does not run, so
`Transport::recv`'s documentation states the rule, and the guide and the
tests' transport follow it: count what is dropped since the last `update`,
and past a limit — 1024 there — answer `None`, which ends the tick's
reading. `UdpTransport` does so by the call (256), for errors that cost it
no work; by the tick is tighter, since each good datagram does not start
the count again. The limit is a trade: what is left behind it waits a
tick, the players' own included.

## A transport says how much it carries

- **`Transport::max_payload(&self) -> usize`**, `MAX_DATAGRAM` unless
  said, so every transport written for 0.6.0 compiles and behaves as it
  did. The connection asks at each flush and fills no packet past it; the
  packets of the handshake and the goodbye, 64 bytes at most, always fit.
  Unity asks each `INetworkLayer` for its `packetPadding` the same way; a
  *remaining* size composes without knowing how many layers there are.
- **Never under `MIN_DATAGRAM`, 1050.** A message's fragments are exactly
  1024 bytes but the last, and every released build disconnects a peer
  that sends another size. So a packet must hold one, with its 26 bytes of
  headers, and a wrapper may add 150. Splitting smaller for a narrow
  transport would need a new protocol version. A smaller answer (0
  included) is `SessionError::PayloadTooSmall` from `host`, `join` and the
  server — before a datagram is sent — and, where there is no `Result` to
  put it in (`Endpoint::server`, `host_on`, `join_on`), an error in the
  log once and packets of 1050. An answer over `MAX_DATAGRAM` counts as
  `MAX_DATAGRAM`, the most any peer reads.
- **Each end has its own.** A packet does not say what it was filled to
  and a receiver takes any up to `MAX_DATAGRAM`, so ends that differ
  understand each other, and nothing is negotiated.
- **`MultiTransport` answers the smallest of its transports'**, not one
  per address. A packet is filled before it is routed. Asking by address
  would be a second method for a wrapper to forget, to win back a few
  bytes a packet on a server that wraps one of its two sockets.
- **Forwarded** by `Box<T>` and `Conditioned<T>`; a forgotten forward
  would answer the default and lose packets, so each has its test. A
  transport that refuses a packet its `max_payload` allowed is now a
  warning, once.
- Replication needed nothing: its snapshots (1000 bytes by default, so
  one still goes in one packet at 1050) are messages like any other, and
  split where they were.

Pinned by `fanalor-net/tests/wrapped.rs`, with a transport that seals (30
bytes: a mark, a direction, a counter, a tag) over the memory network, UDP and a
WebSocket: messages of several fragments beside hundreds of short ones
all arrive, no send is too large, packets are filled to within a few bytes
of the limit, and a relay between the ends sees only sealed datagrams; a
plain client's request, waiting when the host first reads, gets no answer;
a datagram sent back at its sender is refused; a million junk datagrams
hold a receive for 1024 of them; ends of different limits, down to 1050 on
either side; the forwards; 0, tiny and huge answers. The role is checked
there, for a listen server in `fanalor-core/tests/net.rs`, for the lobby
screen in its own tests, and for the dedicated server: `fanalor-server/tests/transport.rs`: the library,
wrapped and on a transport already made, with its lobby, tick rate, LAN
answers and snapshots of six kilobytes. `tests/transport_cli.rs`: the same
through `cli::main` in a process of its own, flags and port file included,
to its goodbye.

## Not yet

- **An encrypted transport in the engine.** It would serve every game,
  and a browser's, through this same seam. It takes a key exchange and an
  authenticated cipher from audited crates (X25519 and ChaCha20-Poly1305,
  or Noise over them) inside the web player's size budget; a server
  identity the client can check — a pinned key, or a token from a login
  service as netcode.io's — without which encryption stops an
  eavesdropper and not one in the middle; a counter and a replay window
  per peer; and a handshake that costs a server no more per stranger than
  d126's cookie. A browser page served over HTTPS may only open `wss://`,
  which today a reverse proxy provides.
- **Fragments smaller than 1024 bytes**, for a transport that carries less
  than 1050: with the next protocol version.
