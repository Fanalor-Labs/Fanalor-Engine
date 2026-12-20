# The 0.6 stages played together (stage 186)

Each 0.6 stage (173a–185) was reviewed alone; this pass played the whole
before the release, as stages 162 and 172 did for 0.5 and 0.5.1: the
workspace suite and the editor's bridge suites on lavapipe, the player
and every sample game under Xvfb, the networked games on real UDP, the
courtyard's 0.6 script by hand natively and in Chromium, the editor's
0.6 script live over its bridge on a sample, on both generated games and
on a standalone one, Fanalor Hub making and opening a project, the web
builds CI builds, the guide, 0.5.3's files migrated, a 0.5.3 game built
against 0.6 by the changelog's "Migrating from 0.5", the benchmarks
against 0.5.3 and the wasm sizes. Three bugs were found and fixed with a
test each; what is larger than a fix is below and in
`docs/superpowers/STATUS.md`.

- **Played.** On the container's lavapipe (Mesa 25.2.8, so
  `LP_NUM_THREADS=1`, decision 164), the logger at `info`:
  - `cargo test --workspace` with `FANALOR_REQUIRE_GPU=1`, a package at a
    time with `--no-fail-fast`: every package passed, none failed, none
    skipped for want of an adapter (`fanalor-scene` 1461, `fanalor-core`
    776, `fanalor-editor` 558, `fanalor-render` 409, `fanalor-physics2d`
    397, `fanalor-assets` 306, `fanalor-audio` 199, `xtask` 180,
    `fanalor-physics3d` 164, `fanalor-net` 132, the courtyard 109, the hub
    87, `fanalor-build` 85, …; counted before the fixes below added their
    tests: the courtyard is now 111 and `fanalor-build` 87). The
    editor's 14 `--ignored` suites under Xvfb (`bridge`, `netplay`,
    `particle_preview`, `game_view`, `authoring`, `prefab_mode`,
    `thumbnails`, `prefab_variant`, `prefab_mode3d`, `view3d`,
    `gizmo3d`, `place3d`, `ragdoll3d`, `snap3d`: all 19 ignored tests,
    20 with the one stage 186 adds), the platformer's `hot_reload`, and
    the Hub's two end-to-end tests: a 3D project on a git tag (a clean
    build 349 s, the reopen 0.6 s, a hot reload 4.6 s), and two projects
    on a git engine (the second on the same version built in 4.3 s, a
    game-only edit 4.2 s, one upgraded between two local tags in 454 s).
  - The player on all 19 scenes of `assets/scenes`, each shot after 12 s:
    every one alive and drawn, no error. The platformer, breakout, dodge,
    the arena and the courtyard as their own binaries.
  - Networked on real UDP, each end its own process, the pilots `--bot`:
    the arena hosted with a client (21 host zaps), and on `arena-server`
    with two (44 zaps); the courtyard hosted (tags and gems both ways),
    and on `courtyard-server` with two (21 tags, 3 gems): the level
    collides by its node names on the server (no "does not collide"
    line), and a tagged client's player fell as a ragdoll and stood back
    up, frame by frame.
  - The courtyard's 0.6 script by hand, natively under Xvfb with real
    `xdotool` input and in Chromium (Playwright, WebGL2): walked to the
    door's panel, a click on Open opened the door and Close shut it, the
    cursor left free; a click on the TV froze and unfroze its game (two
    frames 1.5 s apart: 0 and 110 pixels changed); a finger on the panel
    (below). Footsteps by clip events and the feet on the flights are
    the game's headless tests (`footsteps.rs`, `feet.rs`); the container
    has no audio device to hear them.
  - The editor launched detached, driven over its bridge
    (`instantiate`, `ragdoll_create`, `snap_3d`, `prefab_variant`,
    `prefab_open_in_context`, `thumbnails`, `play`, `stop`) on the
    courtyard, on `new-game`'s 2D and 3D games in the workspace and on a
    `--standalone` 3D game with `--engine-path` (its own `<name>-editor`
    built and its `tests/play.rs` run): a model placed at 2.5 m made a
    ragdoll of 11 bodies (2 boxes, a sphere, 8 capsules), undone and
    redone; snapped to the floor (onto the 3D template's capsule, 1.81 m,
    where it stood above it); a cube's corner snapped to another's (one
    undo put it back) and onto a top face; a model variant written,
    instanced, given `Pickable` and applied; opened in context, the
    context hidden and shown, closed; three prefab thumbnails drawn, at
    most one a frame. The 2D generated game opened, played and stopped.
  - Fanalor Hub built and run detached: New project (2D, an engine
    checkout) built its editor in one cargo run shown as *N of M crates*
    and Open started it detached with its log under the Hub's folder;
    after an engine commit, Open rebuilt only what changed (33 s) and
    started it again.
  - The web builds CI builds, `FANALOR_DIST_PROFILE=release`: every
    script of the CI list on both backends where it runs on both
    (`first-frame`, `courtyard`, `courtyard-touch`, `play`,
    `device-lost`, the 3D scenes', `refusals`, `touch`, `rebind`,
    `options`, `fullscreen`, `pointerlock`, `net`, `arena`) and
    `web-size`. `pointerlock.mjs` failed once on WebGPU ("the game did
    not read the lock back") while a second Chromium ran beside it, and
    passed three times alone.
  - `cargo xtask guide` (all 17 blocks), `cargo xtask migrate --check`
    (41 files up to date) and the benchmarks (below).
  - 0.5.3's files: the engine's and the samples' scenes and prefabs at
    `v0.5.3`, 31 of them out of date by `migrate --check`, all rewritten
    by `migrate` and then up to date; every one is byte for byte the
    file 0.6 ships, but the courtyard's scene and player prefab, which
    0.6 regenerated.
  - 0.5.3's code by the changelog's "Migrating from 0.5", in place in
    `games/`: the platformer, the arena and the courtyard at `v0.5.3`,
    and the 2D and 3D games 0.5.3's `new-game` makes. The only errors
    were struct literals of step 3c's types (`WindowConfig`,
    `PlayParams`, `NetConfig`, `ReplicationConfig`, `LobbyConfig`,
    `Advertise`, `HostOptions`, `LobbyScreenConfig`, `SearchOptions`),
    each rewritten as its table says; then `migrate`, and each game's own
    tests passed (the courtyard's 0.5.3 suite, screenshots and server
    over UDP included), clippy clean, and the editor loaded and played
    the arena and the 3D game. Step 5 moved the 3D game to a repository
    of its own with `--engine-path`: built, `migrate --check`, its tests
    and its editor's `tests/play.rs` passed.
- **Found and fixed.**
  - *The courtyard's camera turned under a free mouse* (natively a
    225-pixel move turned it about 90° with no click; in Chromium a
    hover swung it), so the TV and the door's panel, aimed at by the
    mouse, could not be aimed at. Its look actions bound `MouseMotion`,
    and decision 159 keeps raw motion ungated on purpose — the 3D
    template reads `mouse_look_*` only while the cursor is held. The
    courtyard does the same now (`look::turn_by_mouse`); its pad and
    finger look are unchanged. The test moves the mouse with the cursor
    free, held by a click and let go by Escape.
  - *The editor greeted a game with the engine's demo.* Started with
    `--game` and no scene, it showed its three 2D checkers wherever the
    asset root had `sprites/checker.png` — stage 162's rule — but every
    game `new-game` makes copies that file, so a project opened from the
    Hub (which passes `--game` alone) showed the demo, even a 3D one.
    The demo is the engine's own: never for a game.
  - *A standalone game's upgrade step named `v0.7.0`*, written into the
    template: a game pinned to 0.7 or later (any tag the Hub offers)
    would be told to move to the release it has, or an older one, and a
    Hub upgrade rewrites the pins, not that text. The step names no
    release (`tag = "vX.Y.Z"`).
- **Measured, not changed.** `cargo xtask bench` against 0.5.3, both on this
  machine one after the other: `v0.5.3` (its `--release` build, the only
  profile it has) saved, then 0.6 (the `bench` profile, thin LTO and one
  codegen unit, decision 173b) compared. Of 62 benchmarks, 11 are new in
  0.6 (`pick3d`, `mesh_ray`, `ui/panels-20*`, `thumbnails`,
  `keyframes/events-*`, `ik3d`, `ragdoll3d`); of the 51 measured on both,
  none is past its threshold ("no regressions"), 8 are faster past it
  (`lag/record` −41.8 %, `replication3d/encode-diff-postcard` −33.5 %,
  `interest/grid*` −17.5 to −24.3 %, `tilemap/mesh` −22.5 %,
  `scene/parse` and `scene/load` −16 to −19 %), and the sprite batch is
  the one that grew, +16.6 to +17.0 % (`batch/sprites/10k–100k`, limits
  25–40 %). The two builds' profiles differ, so a change of a few per cent
  either way is the linker's as much as the engine's (d150);
  `courtyard_frame` 126.9 → 118.9 ms headless and 125.0 → 117.8 ms on the
  GPU (lavapipe, 640×360).
  The web builds (`release`, `wasm-bindgen` 0.2.126, `gzip -9`) against
  0.5.3's in `docs/WEB.md`: the
  courtyard 22 638 699 → 23 420 728 bytes (+3.5 %), 6 720 670 →
  6 968 282 gzipped (+3.7 %); the platformer 22 660 860 → 23 422 397
  (+3.4 %), 6 704 968 → 6 950 195 (+3.7 %); the arena 23 309 836
  (6 938 142); the sandbox player 22 885 820 (6 831 171). The 0.6 code
  (clip events, 3D IK, ragdolls, picking, world UI) is the growth. CI's
  `web-size` read the sandbox at 6 820 428 bytes against its budget of
  6 863 507 (decision 164): within it by 43 079 bytes, so the budget is
  kept; the next stage that adds to the player will meet it.
- **Seen, not changed.** The Hub opens a project's editor with `--game`
  and no scene, so the editor shows an empty scene in the game's view
  rather than its first scene; the game names that scene in its code
  (`FIRST_SCENE`), not in `build.ron`, so neither the Hub nor the editor
  can read it (stage 172's Not yet, now met on every Open). The Hub's
  crate count is cargo's estimate until the build ends (*33 of 338*
  became *321 of 321*). The editor logs egui's "widget rect changed id
  between passes" around play, stop and the prefab bar (decision 162). A listen server's client still names the
  host "the server" (decision 169). `cargo xtask guide` leaves the
  guide's `games/my-game` and `games/my-3d-game` and their `Cargo.lock`
  lines behind, as a reader following it would. Two things the
  migration notes, as drafted for the changelog, said loosely: step 1's
  `--game my-game.build.ron` is the samples' form at the workspace root,
  while a `new-game` game's is `games/my-game/build.ron`; and step 5's
  copied `build.ron` keeps its comment naming `games/<name>/build.ron`
  for `dist --manifest`, where the generated one says `game/build.ron`.
- **Not yet**:
  - *A finger cannot press a world panel inside a touch zone.* In
    Chromium a finger on the courtyard's door panel, shown in the right
    half of the screen, did nothing: the right half is the look zone,
    and decision 179b's rule — a zone's finger is never a pointer sample
    — gives it to the look. A finger in the free top-left quarter
    presses it (checked headless). Letting a finger that lands on an
    interactive panel's control take it from the zone, as 170a lets a
    HUD control, reverses 179b's pinned test and is the user's call.
  - The Hub opening a project on its first scene (above).
  - *The Hub starts a game's subsystems it never uses.* It is an `App`,
    so it opens an audio stream and reads an input map, sorting layers
    and render settings from whatever asset root it finds (the engine's
    when started in a checkout), and logs each at start.
  - *`pointerlock.mjs` failed once on WebGPU* ("the game did not read
    the lock back") while a second Chromium ran beside it on the machine,
    and passed three times alone: it depends on the machine's load, and
    why was not found.
  - The rest of 0.6's are in each decision's **Not yet** (173a–185).
