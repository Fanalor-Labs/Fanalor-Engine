# The courtyard plays networked: the server owns its physics, a client predicts only its own character, and a replay pushes nothing (stage 161)

`games/courtyard` (stage 160) becomes a networked game the way `arena`
is: the template's lobby screen (`-- --lobby`), LAN discovery, join by
address, a listen server (`-- --host`), a dedicated server binary,
`courtyard-server`, on `fanalor-server`'s command line, and web clients
over WebSocket (`?join=ws://HOST:7778`, `?lobby`). It needed one engine
change — a prediction step that says whether it is a replay — and
otherwise uses the 3D networking stages 134 and 156 built, as a game
uses them.

## What decides, and what is drawn

- **The server owns the physics and the pickups.** It spawns a player per
  peer from `prefabs/player.prefab.ron` when the lobby starts the match
  (or as one joins it under way), moves each by its own input through the
  same `walk` stage 160 wrote, steps the crates and the door, and takes
  the gems: `gems::collect` runs only where the match is decided — the
  server, or a run alone — so a client's predicted player brushing a gem
  is not a pickup (stage 160's review). Gems are `Replicated` and
  `always_relevant` — four of them, and the HUD counts those left — and
  their despawn is replicated; the crates and the door are `Replicated`
  and always relevant too. They were within interest until stage 162,
  which found the door 21 m from the spawn, past the radius: a client
  took it out of its world and the doorway stood open until its player
  walked within 14 m. Part of the level, asleep most of the time, five
  bodies cost next to nothing to send; interest still leaves the other
  players out (below).
- **A client predicts only its own `CharacterBody3D`** (stage 116's
  prediction, 134's distance in space as its error) **and interpolates
  everything else** (156's wire form). The crates and the door are
  replicated dynamic bodies, and a client's physics would otherwise
  integrate them between snapshots and fight the interpolation:
  `remote::hold_remote_bodies` turns them kinematic with no velocity on a
  client, every frame, so the transform the snapshots bring is the one
  drawn and collided with. Unreal and Godot leave replicated physics to
  the server in the same way (Unreal's replicated movement on a simulated
  proxy, Godot's `MultiplayerSynchronizer`); predicting other bodies
  needs a rollback of the whole world (GGPO, Bevy's `ggrs`), which this
  engine's prediction is not.
- **Known limit**: a predicted player pushing a crate meets the crate
  where the client draws it — a round trip and an interpolation delay
  behind — kinematic, so its prediction is blocked where the server's
  player pushes through, and it is corrected while it pushes. The server
  is right and the crate is where the server put it on every end (the
  test); the player's own feel while shoving is what a predicted
  character against server physics costs in every engine that does not
  roll the world back.
  Measured in stage 162 (the in-memory link of the tests, 5 % loss, 10 ms
  jitter; 150 frames walking or running into crate 1 or 2): a
  correction is at most one tick of the player's own speed — 3.3–3.5 cm
  walking, 8.3–8.8 cm running, a mean of 2.4 and 6.4 cm — and always
  forward; the player never steps back, and 5–14 % of the push's frames
  stall under 1 cm before the next correction catches up, hosted (20 or
  60 ms) and on a dedicated server (60 or 120 ms) alike. The same walk
  with no crate is corrected by exactly zero. The replay meets the
  drawn crate too, so the player stays against the crate as drawn: a
  slight unevenness of pace while shoving, not a snap. Smoothing a
  correction over a few frames, or predicting the bodies a predicted
  character touches, is **Not yet** (3d-overview, "Not in 0.5").
- **Players are a prefab**, cut out of the generated scene by
  `prefab::fragment` as the editor's "save as prefab" cuts one: the
  capsule, its `CharacterBody3D`, `Player`, `Replicated` at priority 4,
  `LagCompensated`, the model and its animator, the feet. A client spawns
  the same file when the server says so (the replication's prefab path).
  A client's copy keeps its model and feet under it once its root takes
  the server's id: `fanalor-replication`'s spawn moves the prefab's own
  links to that id (stage 162; before, they were cut loose and every
  player's model was drawn under the yard's floor on a client). The
  scene keeps no player, and its camera's `CameraFollow3D` follows
  nothing in the file: the game points it at this run's own player once
  there is one (`follow.rs`) — a target already set to another present
  entity is left alone.
- **`Player` is replicated whole** — its speed, gems, velocity (which the
  other ends animate the character by), stun and reload — so every end
  draws every player walking at its speed.
- **Alone by default.** `cargo run -p courtyard`, the editor's Play and
  the web page with no query still walk the yard at once, the player
  spawned for `PeerId::SERVER`; arena opens its lobby by default, the
  courtyard needs `--lobby`. The courtyard is a walk first, and its web
  test reads the minimap where a lobby panel would stand.

## A replay pushes nothing

`move_and_slide` pushes the dynamic bodies it meets (stage 152). A
replay re-runs the inputs the server has not acknowledged, to rebuild the
predicted character's state after a correction; its side effects already
happened in each step's first pass. A push in a replay is that step's
push again — once more per correction, a dozen corrections a second over
a lossy link — on whatever dynamic body the client has beside its
character: one it simulates itself (debris, a ball no one replicates), or
a replicated one a game left dynamic. The courtyard's crates are
kinematic on a client, so they would not move; the rule is for the shape
of the code, which every networked 3D game copies from here.

So the prediction says which it is: `fanalor_replication::Pass::{First,
Replay}`, passed to the simulate closure of `Prediction::step_with_pass`
and `Tick::predict_with_pass` (`step_with` and `predict` call them and
ignore it). The courtyard's `walk` takes the pass and, on a replay, sets
the character's `push_force` to zero around `move_and_slide` and puts it
back after; a footstep or a sound would be skipped the same way. Unreal's
`CharacterMovementComponent` marks its replay of saved moves
(`bClientUpdating`) for the same reason; this engine passes it to the
one function that needs it rather than keeping a flag on the component.
Tested: a replayed step beside a crate leaves it where it was, with the
push force restored; the engine's test counts at most one first pass a
step and as many replays as the prediction's stats say.

## The tag

`E` (the pad's West or right trigger) tags the player nearest the
camera's forward within 0.6 rad and 10 m — straight ahead with none.
A ray from the shooter's eyes, tested on the server over the 3D colliders
at the shooter's view time (`tick.net.rewound_3d`, 156), stuns the player
it meets for 0.75 s; a player tags once every 1.5 s, twice a stun, so a
tagged player is moving again before the next tag can come.

- **The input holds the tag; the simulation fires it.** `Steer.tag` is
  the aim (three `i16`s, under a hundredth of a degree) and a number
  while the button is held; a tag goes off in the step that reads it if
  that player is ready (`Player::can_tag`). Deciding it in the input,
  from the client's world before the step, fired on stale state: a
  snapshot had just put back the server's reload of a tick before the
  last tag reached it, the client fired again, and the server — whose
  player was reloading — refused it. Firing in the simulation makes the
  client's prediction and the server's step fire on the same input.
- **Numbered by the ticks held**, so the server's word on a shot (`hits
  peer 1, 13.0 ticks back`, with `(where it is now, a miss)` when the
  target has moved on since) and the shooter's own (`meets peer 1 on its
  screen`, said in the prediction's first pass) name the same one.
- `Player` carries `stunned` and `reload`: a stunned player asks for no
  ground speed, so it stands, and cannot tag.
- **Every player walks, then the step's tags stun.** The walk is where a
  player that fires starts its reload, and it reads `can_tag` from the
  state before the step; stunning first would let a player tagged in the
  step it fires skip its reload — both sides of a mutual tag would come
  out of the stun ready to fire again. The client stuns nothing itself —
  a stun comes in the server's snapshot — so its predicted walk reads the
  same state the server's does.

## Interest by height

Interest is on at 14 m (`Interest::new`, 134: a grid over the ground
plane, then the distance in space, left at 1.1×). A switchback tower in
the garden's west end has its top floor 16.2 m up: further than the
15.4 m a player leaves at from anywhere on the ground, so a player on top
is out of range of the yard below by height alone, though it stands over
it. Its four flights are ramps of 34° — under `CharacterBody3D`'s 45°
floor — tilted boxes drawn and collided alike, between landings across
both lanes; walls, a spine between the lanes and parapets keep a player
on it. A generator test holds the height above the radius's leaving
distance; gem 2 is on the top floor.

## The server, packaged

`courtyard-server` is `fanalor_server::cli::main` with the courtyard's
game, protocol, lobby (two to four players, late joiners play) and LAN
name, as arena's server is. `build.ron`'s `game` names it (`server:
"courtyard-server"`, and `"arena-server"` for arena): `cargo xtask dist`
and `dist --web` then build it natively in release into
`dist/<name>-server/` with its own copy of the assets, where it finds them
with no arguments. Its own folder, because a server is deployed to
another machine; beside a web build too, because a browser cannot host.
The web build itself names the game's own bin (`--bin courtyard`) when
the manifest leaves it to the package: with `--package` alone cargo built
every bin of it to wasm, the server too, which has no web build.

## Tests

A dedicated server and two clients in one process, over an in-memory
network whose every send waits 60 ms ± 10 and loses one in twenty
(`tests/support/netplay.rs`): the lobby's ready and start; a crate one
player pushes where the server put it on both clients; a gem a client's
player is predicted through, its inputs cut off, still there until the
server takes it; a tag that met the
runner on the shooter's screen hitting on the server within `max_rewind`
(13–15 ticks back; at a run, each would have missed tested now); the
climber despawned on the other client on the tower's top and back on the
way down. The `courtyard-server` process with two bots over UDP, found on
the LAN first. The tower climbed by the keys to the gem on top.
