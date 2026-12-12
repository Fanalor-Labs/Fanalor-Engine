# A new game refuses a name the workspace uses; a peer is named as its session sees it (stage 169)

Amends *A new game is a crate in the engine's workspace, made from a
template* (d110) and *A 3D game is the same crate from 3D defaults* (159),
and gives a name to each thing `PeerId::SERVER` means since listen servers
(*The editor plays a listen server and its clients*, d140). Two names 0.5
left wrong, of the debt 0.5.1 pays.

## A new game's name

`cargo xtask new-game NAME` wrote `games/NAME` for any well-formed name.
A game is a member of this workspace (`games/*`), so its name is a
package's (`my-game`), a library's (`my_game`), a binary's (`my-game`)
and a folder's (`games/my-game`), and some names broke more than the
game:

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
  `cargo build --workspace`; and `cargo -p log` cannot tell the two apart;
- **any package the workspace depends on** (`glam`, `rand`, `winit`):
  `cargo run -p glam`, the next step the task prints, is ambiguous;
- a **binary called after cargo's build directories** (`build`, `deps`,
  `examples`, `incremental`): cargo 1.100 refuses the manifest ("the binary
  target name `deps` is forbidden, it conflicts with cargo's build
  directory names"), and with a member it cannot load every command in the
  workspace fails, `cargo xtask` included. Tried name by name against it:
  `debug`, `release`, `doc` and `target` load;
- a **Windows device name** (`con`, `prn`, `aux`, `nul`, `com0`–`com9`,
  `lpt0`–`lpt9`, in any case): Windows makes no folder or file of that
  name, so `games/con` cannot be checked out or built there.

Now, before anything is written:

- **A folder already in `games/` is said first** (`new_game::free_folder`),
  before cargo is asked: one with no `Cargo.toml` is a member cargo cannot
  load, and "is there already" says why better than its failure would.
- **The workspace's names are read from `cargo metadata --no-deps
  --manifest-path <workspace>/Cargo.toml`** (`new_game::Taken::read`):
  every member package, and its library and binary targets — not its
  tests, benches, examples or build script, which cargo builds apart per
  package. Run with `$CARGO` when cargo set it (as the `cargo fmt` after
  it is). If cargo cannot list them, the task fails saying so rather than
  make a game it could not check.
- **Every package `Cargo.lock` pins is read** (`[[package]]` names, no
  network), the members aside. With no `Cargo.lock` the task says so and
  checks the rest.
- **The template's dependencies are read from its `Cargo.toml`**
  (`Taken::always`) with a TOML parser (`toml_edit`, parsing only, already
  in the lockfile): every table cargo reads dependencies from —
  `[dependencies]`, `[dev-dependencies]`, `[build-dependencies]` and their
  old `_` spellings, as a header, a dotted `[dependencies.log]` table or
  inline, under `[target.<cfg or triple>]` too — each dependency's key
  and, renamed with `package = "…"`, the package's name as well. So a
  dependency the template gains is refused the day it does, as 159's
  reserved type names are read from its code.
- **Cargo's and Windows's names** are a list in
  `new_game/taken/forbidden.rs`, in `Taken::always` with them.
- **Names are compared as cargo and Rust fold them**: lowercase, `-` as
  `_`. A library is its package's name with `_`, so `beta-gamma` meets a
  library `beta_gamma`; and on Windows a binary's debug file is named with
  `_` too (`my_game.pdb` for `my-game`), so two binaries apart only by `-`
  and `_` collide there.
- **The error names what uses it**, every user:
  `` `xtask` is taken by the package `xtask` (crates/xtask/Cargo.toml) and
  the binary `xtask` of `xtask` (crates/xtask/Cargo.toml); a game of that
  name would clash with it in the workspace's build, so choose another ``.
- The order in `create`: a folder that is there already, then a taken
  name, then a type name the template's code uses (159); nothing is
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
| a listen server | "the host" (and a frame after its leave) | "peer n" |
| a dedicated server | "the server" | "peer n" |
| a client | "the server" | "peer n" (its own number too) |

- **A client is "peer n" on every end**, the client's own number
  included: the server numbers them, so a client's lines in different
  ends' logs are matched by its number — the courtyard's tag test does
  exactly that between two clients and a dedicated server. "You" is a
  screen's word (the arena's scores), not the log's.
- **A listen host is "the host" until a frame after its leave.**
  `Endpoint::close_all` and `set_host_plays(false)` turn the host's
  playing off before the `Disconnected(PeerId::SERVER)` they queue is
  read, so `Net` keeps whether the host played at the last two receives
  (`host_played`, cleared with the session), and counts a frame whose
  events hold the host's join or leave as one it plays in — a host turned
  on and off within one frame has both named "the host". A game's "the
  host left" is not "the server left"; the frame after it, a server whose
  host stopped playing is "the server" again.
- **A client's server is "the server"** even when it is a listen server:
  a client's session does not know whether its server plays. So the
  host's own player is "the host" on the host and "the server" on its
  clients, and its lines cannot be matched across ends by name (Not yet).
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
  `fanalor-core` (package, library and template dependency), `log`
  (template dependency and Cargo.lock), `serde` (template dependency),
  `glam`, `rand` and `winit` (Cargo.lock) each refused in both
  dimensions, every user named, with 0 files written (`games/` never
  made), and 0 warnings; `fresh-game` (2D) and `fresh-game-3d` (3D) made
  with the same `Taken`. A synthetic `cargo metadata` refuses 4 names — a
  package, a library by its folded name, 2 binaries — and leaves 5 free
  (a test, an example, a build script, `alpha-two`, `beta`). The
  template's `Cargo.toml` yields its 7 dependencies; a manifest with a
  commented header, a dotted key, a multi-line inline table, 2 renames, a
  dotted dependency table, a `cfg` target, a triple target's dotted table,
  `[build-dependencies]`, `[dev_dependencies]` and decoys (`[features]`,
  `[workspace.dependencies]`, `features` inside a table) yields 11 names.
  `build`, `deps`, `examples` and `incremental` and 14 device names
  (`CON`, `Nul`, `LPT3` among them) are refused, 8 of them through
  `create` with nothing written; `debug`, `release`, `doc`, `target`,
  `console`, `com10`, `lpt` and `null` are free. A lockfile of 4 entries
  (a member, `glam` twice, `windows_sys`) names `glam` once, refuses
  `windows-sys` folded, and names the member as a package only. A
  leftover `games/left-over` with no manifest is "there already" before
  cargo is asked.
- `crates/fanalor-core/tests/net.rs`: `who(PeerId::SERVER)` is "the
  player" with no session, "the server" hosting dedicated, "the host"
  once the host plays, "the server" on a client (even one told to play);
  `PeerId(1..3)` is "peer n" everywhere; a listen host is "the host"
  after its playing is turned off, in the frame that delivers its leave,
  and "the server" a frame later; its joins and leaves — playing turned
  off, on and off within one frame, the session stopped — are named "the
  host" in their frames, 6 of 6; and "the player" once the session is
  gone. The UDP listen-server test names the host and its client from
  both ends.
- `games/courtyard/tests/names.rs` and `games/arena/tests/names.rs`: the
  game alone logs "the player plays"; a listen host and a client over an
  in-memory network log "the host plays", "peer 1 plays", "playing as
  peer 1, predicted" and, once stopped, "the host left"; 0 lines say "the
  server" (the client logs nothing of the host's player).

## Not yet

- **Rust keywords and the built-in library's names** (`fn`, `std`,
  `core`, `test`) are not refused: the workspace still loads, only that
  game fails to build.
- **A client cannot tell that its server plays**, so to a listen
  server's clients the host's player is "the server", and its lines are
  not matched with the host's by name. A later stage could learn it from
  replication (an entity owned by `PeerId::SERVER`) or the lobby (the
  host's entry).
- **A peer's name is a number.** A lobby has players' chosen names; `who`
  does not use them yet, and the arena's scores line keeps its own words
  ("You", "Host", "P2").
