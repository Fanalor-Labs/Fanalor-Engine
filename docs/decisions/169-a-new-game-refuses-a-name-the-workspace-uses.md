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
- a **Rust keyword** (*2026-12-14*, 0.5.3): the game's binary and tests
  name its library by its crate ident (`use my_game::…`), so a game
  called `fn`, `dyn` or `try` does not parse there ("expected
  identifier, found keyword"), and `self`, `super` and `crate` name
  another module (E0432, E0433). The workspace still loads; only that
  game fails, and with it `cargo build --workspace`;
- a **crate of Rust's built-in library** (*2026-12-14*): the game's
  library is passed to its binary and tests by its name, and stands for
  the built-in crate there. `std` fails at once (`std::path` not found)
  and `test` at its tests' harness (`test::test_main_env_args` not
  found); `core`, `alloc` and `proc_macro` build until the binary or a
  test spells `core::mem` or `alloc::vec`, or a dependency's macro
  expands to `::core::…` there.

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
- **Cargo's, Windows's and Rust's names** are lists in
  `new_game/taken/forbidden.rs`, in `Taken::always` with them. Rust's
  (*2026-12-14*): the Reference's 37 strict keywords a game's name can
  spell (not `_`, not `Self`, which a lowercase name cannot spell and
  159 refuses as a type) and its 14 reserved keywords — every edition's
  up to 2024, `gen` included though the workspace is on 2021: a game
  inherits the workspace's edition, and should not stop building the day
  it moves. The weak keywords (`union`, `raw`, `safe`, `macro_rules`)
  are identifiers as a path's first segment and build in 2021 and 2024,
  so they are free. And the built-in library's crates a program names
  without a dependency: `std`, `core`, `alloc`, `proc_macro`, `test`.
  The rest of the sysroot (`libc`, `hashbrown`, `compiler_builtins`,
  `panic_unwind`, …) stable Rust cannot name, and a game of their name
  builds (those on crates.io are in `Cargo.lock` when the workspace uses
  them, and refused for that). Each was tried in a workspace of one
  game shaped as the template's — a `cdylib` + `rlib` library, a binary
  and a test naming it by its crate — with cargo 1.100.
- **What `cargo new` refuses** (`check_name` in cargo's
  `src/ops/cargo_new.rs` and `is_keyword` in `src/util/restricted_names.rs`,
  read on cargo's master on 2026-12-14; cargo's source is not vendored
  here): a keyword, from its own list of 51, which has `Self` and not
  `gen`; `test`;
  `deps`, `examples`, `build` and `incremental` for a package with a
  binary; Windows's devices on Windows only, a warning elsewhere, without
  `com0` and `lpt0`. It only warns for `std`, `core`, `alloc` and
  `proc_macro` ("may be confused with the package with that name in
  Rust's standard library"). Ours refuses all of these, everywhere: a
  game is made to build at once in the workspace and on every platform
  its folder is checked out on, and a name that builds only until the
  first `core::mem` is a trap the task has no reason to set; it also
  refuses `gen`, and the names the workspace itself takes, which `cargo
  new` does not look for. Godot does the same for a script's
  `class_name`: a keyword does not parse, and a name a built-in class has
  is refused ("hides a native class") — the language's own names, not
  only the project's, before the code that would collide is written.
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
- `crates/xtask/src/new_game/tests/rust_names.rs` (*2026-12-14*): the
  Reference's 37 strict and 14 reserved keywords, written out apart from
  the task's list, and the 5 built-in crates (`proc-macro` as the crate
  `proc_macro`) each refused through `create` in both dimensions, 112
  refusals, each message checked whole — "`fn` is a Rust keyword: the
  game's binary and tests cannot name its library `fn`; choose another
  name", "`proc-macro` is Rust's built-in crate `proc_macro`: the game's
  library would shadow it in its binary and tests; …" — with 0 files
  written (`games/` never made); and
  `fn`, `self`, `gen`, `std`, `test` and `proc-macro` refused by this
  workspace's `Taken::read` too. 16 names that only look close — `fn2`,
  `my-std`, `test-game`, `selfie`, `core-wars`, `async-game`, `gen-z`,
  `type1`, the weak keywords `union`, `raw`, `safe` and `macro-rules`,
  and the sysroot's `libc`, `hashbrown`, `compiler-builtins` and
  `panic-unwind` — are made in both dimensions, 32 games. Against
  over-refusal: 12 common game words (`game`, `player`, `world`, `level`,
  `enemy`, `score`, `app`, `main`, `lib`, `engine`, `demo`, `my-game`) are
  free in `Taken::always`, and made — 17 games — but for `game`,
  `player` and `app`, and `world` in 3D, which the template's types
  refuse (159); `main` and `lib` were tried to build in the template's
  shape.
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

*2026-12-14* (0.5.3): Rust's keywords and the built-in library's crates,
the first item here, are refused (*Cargo's, Windows's and Rust's names*,
above).

- **A client cannot tell that its server plays**, so to a listen
  server's clients the host's player is "the server", and its lines are
  not matched with the host's by name. A later stage could learn it from
  replication (an entity owned by `PeerId::SERVER`) or the lobby (the
  host's entry).
- **A peer's name is a number.** A lobby has players' chosen names; `who`
  does not use them yet, and the arena's scores line keeps its own words
  ("You", "Host", "P2").
