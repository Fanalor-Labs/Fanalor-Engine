# 8. Networking

A networked Fanalor game has one authority — a server — and clients that
send it their inputs and draw what it sends back. The sample `games/arena`
is the whole shape in a few hundred lines: two to four players race for a
coin, first to five. `games/courtyard` is the same shape in 3D
([below](#a-3d-match-the-courtyard)).

## A session

`tick.net` is the game's session. Turn replication on, then host or join:

```rust
fn start(&mut self, tick: &mut Tick<'_>) {
    tick.net.enable_replication(ReplicationConfig::default());
    // A listen server: this run hosts on UDP 7777 (native players) and
    // WebSocket 7778 (browsers), and plays too.
    tick.net.host(&HostOptions::default().with_listen(true))
        .expect("the ports are free");
    // Or, elsewhere: tick.net.join("udp://192.168.1.20:7777", NetConfig::default())
}
```

Every end must make its session the same way — the handshake refuses a
client whose channels or `NetConfig::protocol` differ. In a browser only
`ws://` (or `wss://`) can be joined, and nothing can host.

`tick.net.events()` says who came and went this frame. On a listen server
the host's own player joins first, as `PeerId::SERVER`, so one piece of
code spawns every player:

```rust
for event in tick.net.events().to_vec() {
    if let NetEvent::Connected(peer) = event {
        let prefab = tick.prefab(&player_prefab);
        let root = tick.spawn(prefab, &start).expect("spawns").root().expect("a root");
        tick.world.insert(root, NetOwner(peer));
    }
}
```

`PeerId::SERVER` is also the one player of a game alone, and a client's
server: to name a peer in a log line or on screen, ask the session,
`tick.net.who(peer)`. It answers "the player" alone, "the host" on a listen
server (until a frame after its own player leaves), "the server" on a
dedicated server and to a client, and "peer N" for a client on every end,
so a client's lines on different ends can be matched by the number. A
client does not know whether its server plays: to it, a listen host's
player is "the server".

```rust
log::info!("{} plays", tick.net.who(peer)); // "the host plays", "peer 2 plays"
```

## Replication

The server sends the components a game marks replicated, on entities
marked `Replicated`:

```rust
fn register(&self, registry: &mut ComponentRegistry) {
    registry.register::<Score>("Score").replicated();
}
```

`Transform2D` is replicated already. An entity spawned from a prefab is
spawned from the same prefab on each client — its sprite, collider and
children never cross the network — and an entity of the level the client
also loaded is adopted by its id. Each client gets only what changed since
it last acknowledged, the most important entities first
(`Replicated::priority`) inside a byte budget per snapshot
(`ReplicationConfig::bytes_per_snapshot`).

Remote entities are drawn a little in the past, between two snapshots, so
they move smoothly however the network bunches them: the delay is measured
from the link, a few tens of milliseconds on a good one.

## Only what is near: interest

On a big map, a player has no use for what happens on the far side of it,
and sending it costs every player bandwidth. Turn interest management on
and each client is sent only the entities near what it watches:

```rust
ReplicationConfig::default().with_interest(Some(Interest::new(30.0))) // world units
```

What a client watches is, by default, the entities it owns (`NetOwner`).
For a spectator or a camera that roams, give the server points of your
own for that player, each tick if they move:

```rust
tick.net.set_interest_points(peer, vec![camera_position]);
```

An entity that drifts out of range is despawned on that client and spawned
again, with everything that changed meanwhile, when it comes back; an
entity of the level comes back with what the client loaded it with (its
sprite, say). It enters at the radius and leaves a little further out (10 %
by default, `Interest::hysteresis`), so one on the edge does not blink. A
child is sent exactly when the replicated entity at the top of its
hierarchy is. Your own player is always sent to you.

Some things every player must see wherever they are — the score, the
objective. Tick **always relevant** on their `Replicated` component in the
inspector (`always_relevant: true` in the file), or give one entity a
radius of its own (`relevance_radius`). An entity with no transform at all,
like a match's state, is sent to everyone. The Network window shows how many
entities each client is sent and draws its radius on its map.

In 3D it works the same, in metres. A 3D entity is placed on the ground by
its x and z, and what decides is its full distance in space, so a bird
high over a player's head is out of range even when it is right above
them. A point sees only its own dimension: pass a `Vec3` for a 3D camera
and a `Vec2` for a 2D one (`set_interest_points(peer, [camera.translation])`
takes either; for both at once, make each an `InterestPoint` with
`.into()`), and a 3D player you own watches from where it stands. A 2D
point never sends a 3D entity, however close its x and y. To stop
watching the points you set, call `tick.net.clear_interest_points(peer)`.

## Your own player: prediction

Waiting a round trip for the server to move your own player feels like
wading through mud. Instead the client moves it at once and checks with the
server later. Write the movement once, as a function of the entity, its
input and the step:

```rust
fn walk(world: &mut World, entity: Entity, steer: &Steer, step: f32) { /* … */ }
```

The server runs it with each client's input for that step —
`tick.net.input::<Steer>(peer)` in its fixed tick — and a client runs it
through its prediction in its fixed tick:

```rust
tick.predict(&mut self.prediction, steer, walk);
```

When the server's answer arrives, the client puts its player back where the
server says and replays the inputs the server has not seen yet: if both ran
the same steps, nothing moves on screen. It does so at your next fixed
step, for every replicated component of your player: a frame in between
draws them as your last step left them. While your fixed tick does not
call `predict` (the player is dead, say), they are written as they come. Keep `walk` reading only the
entity's own replicated components, the input and the step, and move the
player kinematically rather than with physics forces — the replay runs
`walk`, not the physics step.

## Shots where the shooter saw them: lag compensation

Because remote players are drawn a little in the past, a client aims at
where its target *was*: a round trip and the interpolation delay ago. A
server that tested the shot against where the target is now would make
every player on a slow link lead their targets. Instead it rewinds: mark
what can be shot **lag compensated** (the checkbox under *Replicated* in
the inspector, `"LagCompensated": ()` in the file — it needs a
`Collider2D`), and in the server's fixed tick ask the world as the shooter
saw it when it made this step's input:

```rust
if let Some(steer) = tick.net.input::<Steer>(peer) {
    let seen = tick.net.rewound(tick.world, peer);
    if let Some(hit) = seen.ray(from, aim, range, QueryFilter::new().excluding(me)) {
        // hit.entity was there when this player fired
    }
}
```

`rewound` answers the same `ray`, `cast`, `point` and `overlap_aabb` as
`query2d`, with every lag-compensated collider where it was at the moment
the client says it was drawing — each input carries it — and everything
else (walls, unmarked entities) where it is. Nothing in the world moves.
A shot is rewound no further than the server measured that player's lag
to be — its round trip, how much that varies, the snapshot rate and how
long its input waited, with a little slack — and never more than half a
second (`LagCompensation::max_rewind`), whatever the client claims. So a
player on a quick link cannot pretend to be slow and shoot into the past,
and a player on a slow one is rewound as far as their link really is, up
to that cap; a client claiming the future gets the present. Something
spawned after that moment, or despawned since, is not there to hit; with
interest management on, neither is any replicated collider the client was
not sent (the level's own walls, loaded on every end, always are). The
server keeps a second of history by default (`LagCompensation::history`);
`lag_compensation: None` in the `ReplicationConfig` keeps none, and every
rewound query is live.

Move lag-compensated entities in the fixed tick (`fixed_update`), as you
move anything the server replicates: their poses are recorded after each
fixed step, so a move made in the per-frame `update` is not in the
history until the next step records it, and a shot is tested against
where the step left it.

The arena's zap is one: a bot zaps the nearest other player where it sees
it, and the server's log says how far back each zap was tested.

## 3D

Everything above works the same for a 3D game, with the 3D types.

`Transform3D` is replicated already, as `Transform2D` is. It travels
compressed: the position as three floats, the rotation in 6 bytes, the
scale as one float when it is the same on every axis. That is 23 bytes
where the plain value took 40. A rotation comes back within
1.5 × 10⁻⁴ rad (0.0086°; the worst found is 1.498 × 10⁻⁴) of the one
sent, finer than anything a player can see. A rotation that did not
change is not sent again, so an idle crowd costs nothing. A component of
your own can travel in a smaller form of your choosing too:
`registry.replicate_as::<Health, HealthByte>()` sends a `HealthByte` made
`From` each `Health`.

Prediction needs nothing new: the client predicts a `CharacterBody3D`
moved with `fanalor_physics3d::move_and_slide` as it predicts a 2D one.
When a correction puts the player back, `tick.predict` works out again
which floor it stands on before the replay, in both dimensions. So a
player running down a slope keeps snapping to it through every
correction, and the server agrees with every step.

To lag-compensate in 3D, mark the body **lag compensated** as in 2D. Its
`Collider3D`, and the colliders on its children (each limb of a
character, say), are rewound with it. In the server's fixed tick, ask for
the 3D world as the shooter saw it:

```rust
if let Some(aim) = tick.net.input::<Aim>(peer) {
    let seen = tick.net.rewound_3d(tick.world, tick.physics_3d, peer);
    if let Some(hit) = seen.ray(eye, aim.direction, 100.0, QueryFilter::new().excluding(me)) {
        // hit.entity was there when this player fired; hit.body is what it belongs to
    }
}
```

`rewound_3d` answers the same `ray`, `shape_cast` and `overlap` as
`query3d`, rewound to the same moment as `rewound` and held to the same
`max_rewind`. A game with both worlds can ask both.

With clients on Play, the editor's Network window draws a second map for
3D entities. It shows them from above, with −z up the map.

### A 3D match: the courtyard

`games/courtyard` is the 3D example: a third-person yard where two to four
players push crates, open a hinged door, climb a tower, race for gems and
tag each other. It is arena's shape with 3D types, and four choices worth
copying.

**The server owns the physics.** The crates and the door are dynamic
bodies on the server and are `Replicated`; a client is sent where they
are. Left dynamic on a client, its own physics would move them between
snapshots and fight what it is sent, so the client holds them still and
lets the snapshots place them:

```rust
// Every frame, on a client: replicated dynamic bodies are drawn where the
// server put them, and collide there.
let replicated = world.query::<Replicated>().map(|(e, _)| e).collect::<Vec<_>>();
for entity in replicated {
    if let Some(body) = world.get_mut::<RigidBody3D>(entity) {
        if body.body_type == BodyType::Dynamic {
            body.body_type = BodyType::Kinematic;
            body.velocity = Vec3::ZERO;
            body.angular_velocity = Vec3::ZERO;
        }
    }
}
```

Pickups are the server's too: the courtyard takes a gem only where the
match is decided (`!tick.net.is_active() || tick.net.is_server()`), so a
predicted player brushing one on a client takes nothing until the server
says so.

**A replay pushes nothing.** A client predicts its own `CharacterBody3D`
with the function the server moves it by. After a correction the
prediction replays the inputs the server has not seen yet; a push in a
replay would push again what the first pass already pushed. Ask which
pass it is with `predict_with_pass`:

```rust
tick.predict_with_pass(&mut self.prediction, steer, |world, me, steer, step, pass| {
    // On Pass::Replay the courtyard's walk sets push_force to 0 around
    // move_and_slide, and puts it back after.
    walk(world, physics, me, steer, gravity, step, pass);
});
```

`predict` is `predict_with_pass` with the pass ignored. Skip a footstep
or a sound in a replay the same way.

**Hold the trigger in the input; fire in the simulation.** The tag's
input says the button is held and where it aims; the step that reads it
fires only if the player is ready, on the server and in the client's
prediction alike. A client that decided to fire from its own world before
the step would fire on a state a correction is about to replace, and the
server would refuse the shot. The server tests the ray where the shooter
saw it, with `rewound_3d`; the courtyard logs each verdict with how many
ticks back it tested (13–15 over a 60 ms link), and `(where it is now, a
miss)` when the target has run on since.

**Interest is in space.** The courtyard's interest radius is 14 m:
`Interest::new(14.0)` grids 3D entities over the ground and then measures
the real distance, and a client keeps what it is sent until it is 10 %
further (15.4 m). Its tower's top floor is 16.2 m up, so a player up
there is out of interest of the yard below by height alone, gone from the
others' worlds, and back as it comes down the stairs. What is part of
the level stays: the crates and the door are
`Replicated::default().always_relevant()`, as the gems are. Out of
interest a client takes an entity out of its world, and a door taken out
leaves its doorway open.

Players are spawned per peer from a prefab
(`prefabs/player.prefab.ron`) the server and every client spawn alike;
the scene's camera follows nothing until the game points it at this
run's own player. The courtyard is alone by default: `-- --lobby` opens
the lobby screen, `-- --host` and `-- --join ADDR` skip it, and
`cargo run -p courtyard --bin courtyard-server` is its dedicated server.

Its match plays in one process over an in-memory network whose every send
waits 60 ms, give or take 10, and loses one in twenty: the lobby, a crate
pushed alike on both clients, a tag that hit on the shooter's screen
hitting on the server within `max_rewind`, a player gone on the tower
and back:

<!-- ci -->
```sh
cargo test -p courtyard --test netplay --test tag
```

## Before the match: a lobby

A match rarely starts the moment someone connects. Turn the lobby on — on
every end, before hosting or joining, as replication is — and the server
holds the room: who is in, under what name, who is ready, and who starts
it.

```rust
tick.net.enable_lobby(
    LobbyConfig::default()
        .with_name("Ada")   // this player's name: cut, cleaned, made unique
        .with_min_players(2) // a match starts with at least two
        .with_max_players(4) // one more is refused: "the lobby is full"
        .with_late_join(LateJoin::Refuse), // or Play: drop into a match under way
);
```

`tick.net.lobby()` is the room as this end knows it, and what this end's
player may ask; `tick.net.lobby_events()` what changed this frame:

```rust
if let Some(lobby) = tick.net.lobby_mut() {
    if !lobby.is_ready() {
        lobby.set_ready(true)?;
    }
    if lobby.is_host() {
        lobby.start()?; // refused until everyone is ready, and there are enough
    }
}
for event in tick.net.lobby_events().to_vec() {
    match event {
        LobbyEvent::Started => { /* load the level, spawn a player per entry */ }
        LobbyEvent::Left { peer } => { /* take their player away */ }
        _ => {}
    }
}
```

The host is the listen server's own player — and its leaving ends the
lobby for everyone — or, on a dedicated server, the first player in,
passed to the next in join order when they go. A dedicated server's game
may start the match itself (`start()` there needs no host's word, only
the readiness). What "start" does is the game's: the engine only says
when. Lobby messages travel on a channel of their own, so
`tick.net.received()` never holds one; a client of another build's lobby
is refused at the handshake. A peer that connects and never joins is cut
off after the session's timeout plus `JOIN_GRACE` (12 s by default;
`join_timeout` may lengthen it, never shorten it below that — a client
the session keeps through an outage keeps its place), and with the lobby
on, replication sends the world only to the lobby's players.

The lobby screen does the clicking: `assets/prefabs/lobby.prefab.ron`
(every `cargo xtask new-game` copies it) with `LobbyScreen::open(tick,
&LobbyScreenConfig::for_game("my-game"))`, its `update(tick)` each frame
until it answers `LobbyOutcome::Started`. It hosts, finds games on the
LAN, joins by address, and in the room shows the players, Ready, and
Start for the host. Restyle it in the editor; keep the parts' names. Names
are other people's words: the rows and the status line are plain text
(`rich: false`), not markup — a name of `[size=999]` shows as typed.

## Finding a game on the LAN

A host that sets `HostOptions::discovery` answers probes on UDP 7779
(`DEFAULT_DISCOVERY_PORT`) with its name, players and fingerprint; a
client asks the whole network and lists what answers:

```rust
tick.net.host(
    &HostOptions::default()
        .with_listen(true)
        .with_discovery(Some(Advertise::new("Ada's game", "my-game"))),
)?;
// Elsewhere:
tick.net.discover_game("my-game", NetConfig::default())?;
// ...frames later:
for server in tick.net.discovered() {
    // server.name, server.players / server.max_players, server.address()
    // server.compatible: false for another build — joining it would be refused
}
```

A search probes for `SearchOptions::timeout` (1.5 s), resending as it
goes. A network that drops broadcasts (some VPNs and containers) is
reached by naming addresses in `SearchOptions::targets`. A server answers
each source a few times a second at most, with no more bytes than the
probe brought, and only sources on the local network unless its
`Advertise::scope` is `DiscoveryScope::Anyone`. In a browser there is no
UDP: join by address.

The tests probe over loopback, which every machine passes:

<!-- ci -->
```sh
cargo test -p fanalor-net --test lobby --test lobby_peers --test discovery
```

## A transport of your own

Everything a session says goes through a `Transport`, and the engine's
send it in the clear. A game that encrypts its traffic — or compresses or
counts it — writes a transport around another and gives the engine the
function that makes one:

```rust
use std::time::Duration;
use fanalor_core::net::{
    Address, Datagram, SessionRole, Transport, TransportError, WrapContext,
};

const OVERHEAD: usize = 24;       // a counter and an authentication tag
const MAX_DROPPED: usize = 1024;  // datagrams that do not open, per tick

struct Sealed { inner: Box<dyn Transport>, dropped: usize, /* keys, counters */ }

impl Transport for Sealed {
    fn update(&mut self, now: Duration) -> Result<(), TransportError> {
        self.dropped = 0;
        self.inner.update(now)
    }
    fn send(&mut self, to: Address, payload: &[u8]) -> Result<(), TransportError> {
        let sealed = self.seal(to, payload); // payload.len() + OVERHEAD
        self.inner.send(to, &sealed)
    }
    fn recv(&mut self) -> Result<Option<Datagram>, TransportError> {
        // Anyone can send anything: what does not open is dropped, and
        // counted, or a flood of junk would hold the frame here.
        while self.dropped < MAX_DROPPED {
            let Some(datagram) = self.inner.recv()? else { break };
            if let Some(payload) = self.open(datagram.from, &datagram.payload) {
                return Ok(Some(Datagram { from: datagram.from, payload }));
            }
            self.dropped += 1;
        }
        Ok(None) // what is left waits for the next tick
    }
    // What is left of a datagram: the connection fills no packet past it.
    fn max_payload(&self) -> usize {
        self.inner.max_payload().saturating_sub(OVERHEAD)
    }
    // And forward the rest: reaches, local_addr, local_addrs, take_closed,
    // close.
}

fn seal(inner: Box<dyn Transport>, context: &WrapContext) -> Box<dyn Transport> {
    match context.role {
        SessionRole::Server => Box::new(Sealed::server(inner)),
        // `server` is the address it dials.
        SessionRole::Client { server } => Box::new(Sealed::client(inner, server)),
    }
}

pub fn net_config() -> NetConfig {
    NetConfig::default().with_protocol(PROTOCOL).with_wrapper(seal)
}
```

Every session made with that configuration is wrapped: `tick.net.host`
(give it to `HostOptions::with_config`), `tick.net.join`, the lobby
screen, which hosts and joins with the one. The engine still opens the
ports, and every datagram of the session, from the first, goes through
your transport. The dedicated server is the same, in its binary's few
lines, with every flag meaning what it did:

```rust
fanalor_server::cli::main("my-server", |args| {
    let config = args.options.host.config.clone();
    args.options.host.config = config.with_wrapper(seal);
    my_app()
})
```

If it encrypts:

- **The two directions never share a key and a counter.** Two datagrams
  sealed with one key and one nonce give both away. Derive a key for each
  direction, or put the direction in the nonce; `context.role` says which
  end this is. It is also what lets an end refuse its own datagram sent
  back at it.
- **A counter never starts again under the same key.** The function runs
  for every session, and so does your constructor: agree on fresh keys
  each time rather than starting a fixed key's counter at 0 again. A
  server needs a key and a counter for each client, too.
- The server's private key belongs in the server's binary or its
  environment, never in the client's. A client carries the public one and
  checks the server against it; without that, encryption stops someone who
  listens and not someone in the middle.

And whatever it does:

- Both ends must wrap alike. One that does not is never understood, and
  gives up after `NetConfig::connect_timeout`.
- Forward `local_addrs` and not only `local_addr`: a host has one address
  for UDP and one for WebSockets, and `--port-file` and LAN answers are
  made from them. Forward `take_closed` and `close` too, or a closed
  WebSocket is noticed only at the timeout.
- A wrapper may add 150 bytes to a datagram. With fewer than
  `MIN_DATAGRAM` (1050) left, hosting and joining fail with
  `SessionError::PayloadTooSmall`.
- It wraps datagrams, and not what carries them. A WebSocket opens with an
  HTTP request and its answer in the clear, and its frames can be told
  from other traffic; `wss://` hides that, behind a proxy that has the
  certificate.
- LAN discovery is a socket of its own and stays in the clear. It answers
  anyone on the local network with the server's name and game id, how many
  play and may, whether the match has begun, both ports and the session's
  fingerprint. A dedicated server's command line has it **on** (UDP 7779):
  `--discovery off` for a server that should not say so.
- A transport that replaces the sockets rather than going around them — a
  relay's — is hosted with `tick.net.host_transport` or
  `fanalor_server::Server::new_on`, and joined with `tick.net.join_on`.

The engine has no encrypted transport of its own yet. The tests run a
sealing one (`crates/fanalor-net/tests/support/sealing.rs`: the shape,
without the cryptography) over UDP, WebSockets and memory, and through the
server's command line:

<!-- ci -->
```sh
cargo test -p fanalor-net --test wrapped
cargo test -p fanalor-server --test transport --test transport_cli
```

## Trying it

The arena's dedicated server and two bot clients find it on the LAN,
ready up in its lobby, and play a round to its winner — the same match CI
plays:

<!-- ci -->
```sh
cargo test -p arena --test match
```

The server on its own, for a few seconds (`--seconds`), on free ports:

<!-- ci -->
```sh
cargo run -p arena --bin arena-server -- --asset-root games/arena/assets --udp 0 --ws 0 --seconds 2
```

The arena's server is `fanalor-server`'s command line with the arena's game
in it (`games/arena/src/bin/server.rs`, a few lines). `fanalor-server`
itself serves any scene with no game code — the same flags, `--help` for
the rest (`--tick`, `--max-clients`, `--protocol`, `--bind`, `--lobby`,
`--min-players`, `--max-players`, and `--discovery PORT|off`, `--name`,
`--game`, `--discovery-public` for the LAN):

<!-- ci -->
```sh
cargo run -p fanalor-server -- scenes/sandbox.ron --udp 0 --ws 0 --seconds 2
```

Without `--udp`/`--ws` it listens on 7777 and 7778, answers LAN probes
on 7779, and without `--seconds` it runs until stopped. It answers probes
only from the local network (private, link-local, loopback and VPN-mesh
addresses): a broadcast never crosses a router, so a probe from anywhere
else is a stranger's. `--discovery-public` answers anyone, for a server
you find by address across networks.

At a desk: `cargo run -p arena` opens the lobby screen — Host in one
window, Find on LAN (or Join by address) in another, Ready in both, Start
on the host. `cargo run -p arena -- --host` and `-- --join
udp://127.0.0.1:7777` skip the menu. Or in the editor, without
a second machine or window: open the arena (`cargo run -p fanalor-editor --
--game games/arena/build.ron scenes/main.ron`), set **Window ▸ Network ▸
Clients on Play** to 2, and press Play. The editor's world hosts and plays;
two clients run inside the editor, each drawn as a map of what it sees. Turn
up the latency, jitter, loss or cap the bandwidth there and watch the
clients cope; the Profiler's `net …` counters show the round trip and the
traffic, frame by frame.

A web build of the arena joins a server from its page's address:
`index.html?join=ws://HOST:7778` (a page cannot search the LAN, nor host).

The courtyard's server, the same way, and its match against that process
over UDP with two bots:

<!-- ci -->
```sh
cargo run -p courtyard --bin courtyard-server -- --asset-root games/courtyard/assets --udp 0 --ws 0 --seconds 2
cargo test -p courtyard --test server
```

A game whose `build.ron` names its server — `game: (package:
"courtyard", server: "courtyard-server")` — ships it with `cargo xtask
dist`, natively or `--web`, in `dist/<name>-server/` beside its own copy
of the assets, where it runs with no arguments. A web build's players
join it with `index.html?join=ws://HOST:7778` (and `?lobby` for the
courtyard's lobby screen). The courtyard's lobby is laid out for a
phone held either way, every button a finger's size, but a phone's
browser raises no keyboard for its name and address fields (winit's web
backend has none to raise): a phone joins with `?join=` and readies up
in the room.

A server can stream a big world around every player it hosts, and its
clients stream the same scenery: [chapter 10](10-big-worlds.md).
