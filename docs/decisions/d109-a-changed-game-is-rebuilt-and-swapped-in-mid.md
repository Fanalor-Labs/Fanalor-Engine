# A changed game is rebuilt and swapped in mid-play, through the registries

Stage 77. The editor watches the game crate named by the manifest
(`fanalor_core::game::watch`, found with `cargo metadata`), and a change to
a `.rs` file or the manifest — not under `target`, and not a read, which
inotify reports too — queues a build. The build runs off the frame
(`game::builder`, cargo's stderr read on its own thread); the old code keeps
running until it is done. A library that built is opened and installed
in place of the old one, mid-play too; a change made during a build queues
one more, so the last edit is the one built.

- **The swap is the scene's own round trip** (`game::swap::rebuild`): the
  world written out through the old library's registry, cleared — entities
  and storages — and read back through the new one's, then the old library
  retired: kept loaded, never closed, while the editor runs (below). What survives is what a scene file keeps: every entity with a
  `SceneId` and its registered components, a body's velocity included.
  The play session goes on with a fresh game from the new library, whose
  `start` runs again. Fyrox reloads the same way, by serializing its scene
  across the swap; Unity's domain reload does too, and loses what it does
  not serialize, as this does.
- **State that must outlive an edit lives in a component.** The
  platformer's count moved from its `Platformer` struct to `CoinCounter
  { taken, total }`, which a save, a play snapshot and a reload all carry;
  `start` sets the total only on a counter that has none.
- **Built with the editor.** The build is `cargo build --lib -p <game>`
  plus `-p fanalor-editor` (or the game's editor launcher) when the editor
  is in the game's workspace, with the editor's profile: every package
  named takes part in resolving features, so every dependency resolves
  the ones the running editor was built with, or the stamp would refuse
  the result. `--lib` builds their libraries and no executable: the
  running editor's is never relinked, which Windows refuses while it runs
  (#244); cargo refuses `--lib` only when no package named has a library.
  A library the stamp refuses after such a build was built from what this
  editor no longer is — the engine types the game shares with it moved
  (other features or versions resolved, a listed type's layout changed),
  another engine version or toolchain was picked up — so the editor keeps
  the old code and asks to be closed and opened again. An edit to the
  editor's own sources alone never reaches the game's library, and an
  engine edit inside function bodies is accepted.
- **A superseded library is never unloaded while the editor runs.** The
  editor drops it without `close` (it stays mapped until the process
  ends) and forbids `unsafe`, so it cannot call `close` at all. Its code
  may still be reached from where no swap finds it — a side world drawn
  around a prefab, a network play client, a scene read in flight on a
  worker, a replication server's component names — and unloading under
  any of them crashed (#246). What the swap reaches it still renews: the
  prefab store's copy of the registry, and a network play session, which
  is ended and started again on the new game — the server's replication
  rebuilt from the new registry, every client made anew with the scene
  as it is — and the Network window says so. A client keeping the old
  game would run the old code, and a replication session numbers the
  components of the registry it started with.
- **What a kept library costs**: the copy it was loaded from, mapped and
  not read again, until the editor exits; the pages relocated at load
  stay resident. The copies go in `fanalor-games/` beside the library
  (`<target>/<profile>/` for the editor's own builds), not the temporary
  folder: the build's disk is sized for build output, where `/tmp` may be
  memory (tmpfs), `std::fs::copy` shares blocks on file systems that
  clone (btrfs, XFS, APFS, ReFS), and `cargo clean` takes them. The cost
  is mostly Linux's: there a debug library carries its debug information
  (the platformer's is ~180 MB, ~6 MB of it code and data), where Windows
  (`.pdb`) and macOS (object files, `.dSYM`) keep it beside the library,
  which is not copied. The editor counts what it has retired, logs it,
  and the Game menu says what a restart frees; past 2 GiB — a dozen
  reloads of a Linux debug game the platformer's size, a small share of
  the gigabytes its target folder holds — so does a line over the scene.
- **Whose copies are whose.** Every process copying into a folder holds
  an exclusive lock (`File::try_lock`) on a `<owner>.lock` of its own
  there for its life and names its copies `<owner>-<n>-<file>`, each made
  with `create_new`. Before copying, it removes the copies of owners whose
  lock it can take — gone — or that have no lock file; a running editor's,
  or a test's, are left alone. The lock is taken under another name and
  renamed into place, so a sweep never finds it unheld while its owner
  lives.

- **The game lives in the editor's workspace.** Found by the scratch-crate
  test: built from a workspace of its own, a game's engine crates came out
  with every flag the editor's had and other `-C metadata` — cargo hashes a
  path dependency by its path *from the workspace's root* — so other
  `TypeId`s, and the stamp refused it (`Mismatch::Types`, as it should).
  A game and the editor that plays it share one workspace; the template of
  78 puts the editor in the game's.
- **A failed build is shown, not hidden**: a line over the scene and the
  Game menu say the old code runs — or, for a library the stamp refused,
  why — the menu lists the compiler's errors with where they are
  (`builder::summary`), and the log has them. Game ▸ Rebuild builds on
  demand.
- **A scene the new types cannot read** — a component whose saved value
  the edited type no longer accepts — is read back through the old
  library's, which wrote it; the old game goes on and the menu says why.
- **Not yet**: `split-debuginfo = "unpacked"` on Linux, which would leave
  a debug library's debug information in `.dwo` files beside it and its
  copies a few megabytes, as on Windows and macOS. It changes the dev
  profile every crate of the workspace, the game and the editor build
  with, and what debuggers and backtraces read, so it is a decision of
  its own, not a patch release's.

Rejected: **patching code in place** (hot-patching functions, as
`hot-lib-reloader` or Live++ do) — the world would keep values of the old
types, whose layout the edit may have changed; the round trip through text
is the one migration that cannot misread a field; **reloading only between
plays** — the iteration loop this stage exists for is a level being played
while its code is edited; **building the game alone** — its dependencies
would resolve fewer features than the editor's, and every rebuild be
refused.

Pinned by `game/builder.rs` (a command that succeeds is built; one that
fails answers cargo's own words; the summary is the errors and where they
are), `game/watch.rs` (an edited source is a change; notes and build
output are not), the editor's `game/source.rs` (built with the editor when
they share a workspace; this workspace's platformer found by `cargo
metadata`), `games/platformer/tests/plugin.rs` (a reload mid-play keeps
the walker where it was and the count, and the new code walks it on) and
`tests/hot_reload.rs`, ignored by default for its build: a scratch crate
built, played, its tick's constant edited, the edit seen, rebuilt, swapped
in mid-play with its `Mover`'s distance carried across and the new speed
applied; then a broken edit that fails to build, names the error, and
leaves the last good code running. Checked by hand: the editor under Xvfb
playing the platformer, `WALK_SPEED` edited in `walker.rs`, rebuilt and
swapped in three seconds later, the walker at the new speed and the
counter as it was.
