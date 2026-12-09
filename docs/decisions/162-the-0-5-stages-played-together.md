# The 0.5 stages played together (stage 162)

Each 0.5 stage (132–161) was reviewed alone; this pass played the whole,
as stage 130 did for 0.4: the games headless and shot, the editor driven
live on a 3D project, the web builds and the benchmarks measured, and the
0.4 scenes checked for 2D regressions. What it found is fixed with a test
each; what is larger than a fix is a **Not yet** in the decision it
belongs to.

- **Played.** Headless on lavapipe (`FANALOR_REQUIRE_GPU=1`), the logger
  on, through throwaway harnesses over `Headless`: the courtyard alone
  (walk, run, tag, look), hosted (a listen server through `Session::Host`
  on real UDP, the lobby readied and started, both ends drawn) and on a
  dedicated server with two clients (in memory at 20–120 ms, and
  `tests/server.rs`'s `courtyard-server` process over UDP); the
  platformer's first level and its pause menu; arena's match; the
  `character` example driven by its keys. Screenshots of each end looked
  at. The editor, under Xvfb, driven by `xdotool` and the bridge: the
  courtyard's project and a scratch 3D project opened, navigated (orbit,
  fly), a glTF model placed three ways (double-click, drag-and-drop, the
  bridge's `instantiate`), moved by the gizmo, played with the cursor
  grabbed by a click and given back by Escape, stopped, undone; then a
  prefab cut around a 3D cart holding a model instance, migrated, reopened
  and instanced back at a 3D point. `tests/place3d.rs` replays the bridge
  part in CI.
- **Found and fixed.** A client's copy of a replicated prefab lost its
  children — the root took the server's id and the next parent pass cut
  the children loose, so every courtyard player's model was drawn under
  the floor on a client (`fanalor-replication`'s spawn). The courtyard's
  door and crates were inside interest only near the spawn, so a client's
  doorway stood open; the level's bodies are always relevant. The
  `character` example's clips scaled its body, so its collider grew into
  the crate it pushed; a `Look` child takes the clips. Every game warned
  `no strings for en` at start; a game with no `locale/` folder logs it
  as information. In the editor: a playing game never got a click or the
  wheel in the game view (egui kept them; decision 151); a prefab cut
  around a model instance doubled the model on the next sync; a model
  tile armed no drag, so the 3D drop of stage 146 never happened; a
  double-click on a folder acted on the tile that replaced it; a game's
  project started with no scene opened the engine's 2D demo; MCP
  `prefab_instantiate` placed a 3D prefab at a 2D point; the bridge could
  not place a model or cut a prefab (`instantiate`, `prefab_create`, MCP
  `editor_instantiate`). The CHANGELOG's 0.5.0 entry lists each.
- **Measured, not changed.** Decision 161's known limit: a predicted
  player pushing a crate is corrected by at most a tick of its own speed
  (3.5 cm walking, 8.8 cm running), always forward, stalling on 5–14 % of
  the push's frames, hosted and dedicated alike — an uneven pace, not a
  bug; smoothing it is **Not yet** (3d-overview, "Not in 0.5"). The web
  builds (`cargo xtask dist --web`, `wasm-bindgen` 0.2.126) all build and
  grew about 11 % since stage 148 (stages 149–161); `docs/WEB.md` records
  the sizes, and whether the growth is accepted or a budget is set is the
  user's call. The benchmarks, base against head as CI runs them, held
  but for three flagged on a loaded machine; reruns put two at noise, and
  `physics3d/pile/1k-bodies` (no code it runs changed, its own spread
  over its threshold) was left to the PR's CI bench job on a quiet
  runner. `courtyard_frame` held: headless 113.1 → 112.8 ms, GPU 116.4 →
  105.5 ms (lavapipe, 640×360).
- **2D regressions: none.** Every 0.4.0 sample scene (`assets/scenes/*`,
  dodge, breakout, arena, at tag `V0.4.0`) opens in the editor as a
  version 1 file with the same entity count and a pixel-identical 2D view
  as after `cargo xtask migrate` (the platformer differs by 25 pixels of
  text antialiasing); migrated, each passes `--check`. The
  text and shaping references are byte for byte 0.4.0's, and the
  `fanalor-scene`, `fanalor-render`, `fanalor-core` and `fanalor-assets`
  suites ran on lavapipe with none skipped for want of an adapter.
- **Seen, left for 0.5.1.** In edit mode a HUD button shows its
  `Sprite2D`'s own colour, its face written only while the game runs (the
  platformer's white Save and Fullscreen buttons read as blank boxes;
  0.4.0 does the same). Alone, a game logs its player as "the server"
  (`PeerId`'s `Display`). The Scene menu's Spawn items are 2D only (3D
  entities are under the hierarchy's Create ▸ 3D). Debug builds log egui's
  "widget rect changed id between passes" as hierarchy rows reorder
  during play.
- **Not yet**: the editor's game view passes no cursor position to a
  playing game, so a game that aims at the cursor does not work there
  (decision 151); courtyard on the web in Chromium was left to the PR's CI
  web job (no browser in the container).
