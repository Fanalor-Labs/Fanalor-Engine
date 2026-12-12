# A new game refuses a name the workspace uses; a peer is named as its session sees it (stage 169)

Amends *A new game is a crate in the engine's workspace, made from a
template* (d110) and *A 3D game is the same crate from 3D defaults* (159),
and gives a name to each thing `PeerId::SERVER` means since listen servers
(*The editor plays a listen server and its clients*, d140). Two names 0.5
left wrong, of the debt 0.5.1 pays.

## A new game's name

`cargo xtask new-game NAME` wrote `games/NAME` for any well-formed name.
A game is a member of this workspace (`games/*`), so its name is a
package's (`my-game`), a library's (`my_game`) and a binary's
(`my-game`), and some names broke more than the game:

- a **package** the workspace has (`fanalor-platformer`, whose folder is
  `games/platformer`, so the folder check missed it): cargo refuses every
  command in a workspace with two packages of one name;
- a **binary** another package has (`courtyard-server`, `xtask`): two
  binaries written to one file, one over the other — cargo warns that
  this "may become a hard error", and meanwhile `dist` may ship the wrong
  one;
- a **dependency the template gives every game** (`log`, `serde`, the
  engine's crates): the game's binary links its own library and the
  dependency under one name and does not build (E0464), which fails
  `cargo build --workspace`; and `cargo -p log` cannot tell the two apart.

Now, before anything is written:

- **The workspace's names are read from `cargo metadata --no-deps`**
  (`new_game::Taken::read`): every member package, and its library and
  binary targets — not its tests, benches, examples or build script, which
  cargo builds apart per package. Run with `$CARGO` when cargo set it.
  If cargo cannot list them, the task fails saying so rather than make a
  game it could not check.
- **The template's dependencies are read from its `Cargo.toml`**
  (`Taken::template`), every dependency table cargo reads — so a
  dependency the template gains is refused the day it does, as 159's
  reserved type names are read from its code.
- **Names are compared as cargo and Rust fold them**: lowercase, `-` as
  `_`. A library is its package's name with `_`, so `beta-gamma` meets a
  library `beta_gamma`.
- **The error names what uses it**, every user:
  `` `xtask` is taken by the package `xtask` (crates/xtask/Cargo.toml) and
  the binary `xtask` of `xtask` (crates/xtask/Cargo.toml); a game of that
  name would break the workspace's build or overwrite what it builds, so
  choose another ``.
- The order in `create`: a taken name, then a type name the template's
  code uses (159), then a folder that is there already; nothing is
  written until all three pass.

## A peer's name

`PeerId::SERVER` is three things: the one player of a game alone (the
courtyard and the arena spawn it as `PeerId(0)`), a listen server's own
player, and a client's server. Its `Display` says "the server", right only
for the last, so a game alone logged "the server plays" and a listen
host's tag "the server's tag 0 hits peer 1". The games had no other name
to use.

**`Net::who(peer) -> String`** names a peer as this end's session sees it:

| This end | `PeerId::SERVER` | a client `PeerId(n)` |
| --- | --- | --- |
| alone (no session) | "the player" | "peer n" |
| a listen server | "the host" | "peer n" |
| a dedicated server | "the server" | "peer n" |
| a client | "the server" | "peer n" (its own number too) |

- **A client is "peer n" on every end**, the client's own number
  included: the server numbers them, so the number is the one name all
  ends share, and one end's log line is matched with another's by it —
  the courtyard's tag test does exactly that. "You" is a screen's word
  (the arena's scores), not the log's.
- **A listen host stays "the host" in the frame its player leaves.**
  `Endpoint::close_all` and `set_host_plays(false)` turn the host's
  playing off before the `Disconnected(PeerId::SERVER)` they queue is
  read, so `Net` remembers that its session's host played (`host_played`,
  taken at every receive and at `stop`, cleared with the session) — a
  game's "the host left" is not "the server left". A server whose host
  played once stays "the host" for the rest of its session.
- **A client's server is "the server"** even when it is a listen server:
  a client's session does not know whether its server plays.
- `PeerId`'s `Display` is unchanged ("the server", "peer n"): it is the
  id's, not the session's.

The courtyard and the arena log every player through it: who plays and
leaves, who starts the match, who wins a round, whose tag or zap hits
whom, and who a client plays as. The courtyard's on-screen tag line used
to be said inside the prediction's closure, which holds the tick; now
`tag::seen_on_screen` answers whom the tag met and
`tag::say_seen_on_screen` says it after the step, with the session.

**What the engines do.** Unreal's `ENetMode` is the same four-way split —
`NM_Standalone`, `NM_ListenServer`, `NM_DedicatedServer`, `NM_Client` —
and code names the local player by it; Unity's Netcode answers `IsHost`,
`IsServer` and `IsClient`, the host being both; Godot gives the server
peer id 1 in every case and leaves telling a listen server from a
dedicated one to the game. Ours is Unreal's: the session knows which of
the four it is, so it, not each game, says the name.

**Pinned by**:

- `crates/xtask/src/new_game/tests/taken.rs`: this workspace's
  `fanalor-platformer` (package and library), `xtask` (package and
  binary), `courtyard-server` and `arena-server` (binaries),
  `fanalor-core` (package, library and template dependency), `log` and
  `serde` (template dependencies) each refused in both dimensions, every
  user named, with 0 files written (`games/` never made); `fresh-game`
  (2D) and `fresh-game-3d` (3D) made with the same `Taken`. A synthetic
  `cargo metadata` refuses 4 names — a package, a library by its folded
  name, 2 binaries — and leaves 5 free (a test, an example, a build
  script, `alpha-two`, `beta`). The template's `Cargo.toml` yields its 7
  dependencies, and a manifest of every table form 6.
- `crates/fanalor-core/tests/net.rs`: `who(PeerId::SERVER)` is "the
  player" with no session, "the server" hosting dedicated, "the host"
  once the host plays, "the server" on a client (even one told to play);
  `PeerId(1..3)` is "peer n" everywhere; both leaves of a listen host (its
  playing turned off, then the session stopped) are named "the host" in
  their frames, 2 of 2; and "the player" once the session is gone. The
  UDP listen-server test names the host and its client from both ends.
- `games/courtyard/tests/names.rs` and `games/arena/tests/names.rs`: the
  game alone logs "the player plays"; a listen host and a client over an
  in-memory network log "the host plays", "peer 1 plays", "playing as
  peer 1, predicted" and, once stopped, "the host left"; 0 lines say "the
  server".

## Not yet

- **Rust keywords and the built-in library's names** (`fn`, `std`,
  `core`, `test`) are not refused: the workspace still loads, only that
  game fails to build.
- **Names of the workspace's other dependencies** (`glam`, `rand`) are not
  refused: the game builds, but `cargo run -p glam` — the next step the
  task prints — needs a version to tell the two packages apart. Refusing
  them means reading the resolved graph (`Cargo.lock`, or `cargo metadata`
  with dependencies).
- **A peer's name is a number.** A lobby has players' chosen names; `who`
  does not use them yet, and the arena's scores line keeps its own words
  ("You", "Host", "P2").
