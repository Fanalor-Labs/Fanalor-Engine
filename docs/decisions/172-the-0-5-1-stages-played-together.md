# The 0.5.1 stages played together (stage 172)

Each 0.5.1 stage (164–171) was reviewed alone; this pass played the
whole before the release, as stage 162 did for 0.5: the samples and the
player under Xvfb, the networked games on real UDP, the editor driven
live through its bridge, the generated games, the web builds in
Chromium, the guide, the benchmarks and the migration check — and looked
at whether the spec's goals hold together rather than each in its own
test. One bug was found and fixed with a test; what is larger than a fix
is below and in `docs/superpowers/STATUS.md`.

- **Played.** On the container's lavapipe (Mesa 25.2.8, so
  `LP_NUM_THREADS=1`, decision 164), the logger at `info`:
  - `cargo test --workspace` with `FANALOR_REQUIRE_GPU=1`, so no GPU test
    skipped for want of an adapter; the editor's ten bridge suites CI
    runs under Xvfb (`bridge`, `netplay`, `particle_preview`,
    `game_view`, `authoring`, `prefab_mode`, `prefab_variant`, `view3d`,
    `gizmo3d`, `place3d`).
  - The player on all 18 scenes of `assets/scenes`, each shot after
    12 s; the platformer, breakout, dodge, the arena alone and the
    courtyard alone as their own binaries.
  - Networked, each end a process on one display, its pilot `--bot` so
    the lobby readied and started: the arena hosted with a client
    joined, and on `arena-server` with two clients; the courtyard the
    same, hosted and on `courtyard-server`.
  - The editor launched detached on the courtyard (`--game
    games/courtyard/build.ron scenes/main.ron --bridge`), driven by a
    script over the bridge and `xdotool`: the game view shown, played, a
    click grabbing the cursor and two mouse moves turning the camera,
    `move_forward` held 90 frames (the player walked into a gem: "Gems 1
    (3 left)"), Escape, stopped, the scene back unchanged. The two
    generated games played there too: the 2D one walked right and
    jumped off its floor, the 3D one walked and jumped.
  - `cargo xtask new-game` refusing `courtyard-server`, `log`,
    `fanalor-platformer`, `xtask`, `deps`, `con` and `glam`, each naming
    what uses it, and `My_Game` as no game name, writing nothing; then the guide's own
    `my-game` and `my-3d-game` made, tested (the phone tests among them),
    linted as CI lints them and built for the web.
  - The web builds CI builds, with `FANALOR_DIST_PROFILE=release` as CI
    does: the courtyard (`courtyard.mjs`, both backends, and
    `courtyard-touch.mjs`: a thumb walked it into a gem, a finger tagged
    once, sound started on the touch's lift) and the platformer
    (`play.mjs`, `touch.mjs`, `device-lost.mjs`).
  - `cargo xtask guide` (all 13 blocks), `cargo xtask migrate --check`
    and `cargo xtask bench`.
- **The goals, together.**
  - *A lost device*: the platformer's WebGPU device destroyed after its
    first frame drew nothing more, logged the loss once and put "the GPU
    stopped; reload the page" on the page, with 0 panic lines in 5 s;
    natively the workspace suite's loss tests pass on lavapipe.
  - *Mesh colliders headless*: the courtyard's level collides by boxes
    (decision 160), so the pass gave a copy of its assets a
    `level.glb.import.ron` of `colliders: Mesh` and took the floor's box
    out of the scene. On `courtyard-server` with two bot clients the
    players stood on the level's mesh, took 2 gems and tagged 17 times,
    with no "does not collide" line; the same copy without the import
    file dropped both players through the floor (0 gems). The level as
    mesh colliders, 0.6's plan, already holds on a server.
  - *The editor's game view*: in play the courtyard read the cursor
    (a click grabbed it, the mouse turned the camera), its HUD drew in
    the view's size with its controls line, and the platformer's Save
    button rests while editing and hovers under the real pointer in play
    (`tests/game_view.rs`).
  - *Touch*: the courtyard by finger in Chromium, the platformer's stick
    by finger, and both templates' headless phone tests.
  - *Names*: alone a game logs "courtyard: the player plays" and
    "arena: the player plays"; a listen host logs "the host zaps peer 1"
    and "the host's tag … hits peer 1"; a dedicated server's lines name
    "peer 1" and "peer 2". A listen server's client still calls the host
    "the server" ("peer 1's tag … meets the server on its screen"),
    decision 169's known limit.
- **Found and fixed.** The bones sample's knees never bent: its walk
  clip keyed `shin_l` and `shin_r`, but a track names its entity by the
  path from the player and each shin hangs under its thigh, so the
  player wrote nothing and warned once ("nothing to animate for
  Rotation2D on \"shin_l\" …"). Shipped so since stage 102; the sample's
  test only checked the shin straight at the loop. The tracks are
  `thigh_l/shin_l` and `thigh_r/shin_r`, and the test asserts the knee
  passes 0.6 rad (the clip keys 0.7).
- **Measured, not changed.** The web builds (`release`, `wasm-bindgen`
  0.2.126) grew a little since stage 162: the courtyard 22 559 412 →
  22 622 270 bytes (+0.3 %), 6 681 711 → 6 709 795 gzipped (+0.4 %); the
  platformer 22 577 379 → 22 633 543 (+0.2 %), 6 673 075 → 6 695 018
  gzipped (+0.3 %). The sandbox player's budget (decision 164) is CI's
  check and was not rebuilt here. `cargo xtask bench` ran its
  whole suite (51 benchmarks, all measured, none skipped for want of an
  adapter): `courtyard_frame` 92.2 ms headless and 96.4 ms on the GPU
  (lavapipe, 640×360), `batch/upload/100k` 495 µs (stage 165's upload
  helper), `physics3d/pile/1k-bodies` 3.53 ms. No 0.5.0 base was built
  beside it in the container, and stage 162's numbers came from another
  machine, so the regression check is the PR's CI bench job, base
  against head.
- **Seen, not changed.** The editor opened with `--game` and no scene
  shows an empty, untitled scene in its 2D view, even for a 3D game whose
  `editor.ron` asks for the 3D view; the guide and the READMEs always
  pass the first scene (`scenes/main.ron`), and with it the 3D view
  opens. The editor's play tint (Unity's, `PLAY_TINT` in the viewport
  panel) turns the game view bluish while playing, on purpose, so play
  mode is never missed. A game whose library
  was built apart from the editor is refused with the reason (`its
  engine types differ…`), as `game/stamp.rs` intends: the pass hit it
  by building the editor's tests alone first.
- **Not yet**:
  - The editor opening a game's first scene, and its default view, when
    started with `--game` and no scene.
  - A client naming its listen server "the host" (decision 169).
  - Courtyard on a real phone (decision 171's checklist), and on the web
    by a person rather than Chromium's emulated touch.
  - The rest of 0.5.1's are in each decision's **Not yet** (164–171).
