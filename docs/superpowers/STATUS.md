# 0.5 progress — where to pick up

Working file, beside the spec (`specs/0.5-3d.md`). Delete it with the
spec once 0.5 lands.

## Done (reviewed, merged to `main`)

Stages 132–161 are built, cold-reviewed, fixed and merged. Each stage has
its README roadmap row, its CHANGELOG notes under Unreleased and its
decision in `docs/decisions/` (indexed in `docs/ARCHITECTURE.md`); the
guide's 3D chapters are `docs/guide/13-3d.md` and `14-models.md`, and
3D sound is in `06-audio.md`.

| Stages | What | PR |
| --- | --- | --- |
| 132–148 | names, `Transform3D`, the 3D pass and frame, materials, lights, shadows, sky, exposure, glTF, the 3D view, gizmos, 3D physics I | #168 |
| 149 | 3D physics II: compounds, sleeping, events | #174 |
| 150 | fixed-step pose interpolation, both dimensions | #175 |
| 151 | mouse look: raw motion, cursor grab, pointer lock | #176 |
| 154 | 3D animation: authoring and imported clips (built beside 152) | #177 |
| 152 | 3D physics III: queries, CCD, characters, the camera rig | #178 |
| 153 | 3D physics IV: joints | #179 |
| 155 | skeletal skinning (built beside 153) | #180 |
| 156 | 3D networking: wire form, lag compensation | #182 |
| 157 | 2.5D: `Sprite3D`, 2D on 3D surfaces, `UiFollow` | #183 |
| 158 | 3D audio: one listener per dimension, `spatial3d` | #184 |
| 159 | `cargo xtask new-game --3d` | #186 |
| 160 | `games/courtyard` I: the 3D sample, `TickAudio::play_at` | #187 |
| 161 | `games/courtyard` II: networked, `Pass::Replay`, server in `dist` | #190 |

PR #189 fixed the arena match test's rare "rewound 0.0 ticks" on
Windows: a client's interpolation clock ran past the newest snapshot
through a server stall, so its view time named a tick the server had
not reached and the shot was tested unrewound. The clock now waits at
the newest snapshot (`Timeline::advance`, decisions d138 and d143).

PR #181 fixed CI on the way: the 3D physics gate and the benchmarks
now compare the PR against its base on the same runner, and the head is
really rebuilt after the base (decisions 148, "The gate", and d150).

## Next: stage 162, then 163

Nothing is in flight: no branch or agent holds unmerged work. Pick up
at the spec's "### 162" (dogfood), then 163 (release 0.5.0).

Per stage, as the spec's "## Execution" says: implementer → cold
reviewer → fixes → docs (the decision, CHANGELOG, the README and website
roadmap rows, this file, the guide chapter the stage names) → PR.

Notes from 161 for 162 (decision 161):

- **A predicted player pushing a crate** collides with the kinematic
  crate where its client draws it, so it is corrected while it pushes;
  the server's result is right on every end. Play it hosted and on a
  dedicated server, judge whether it reads as a bug, and record it as
  Not yet if a fix is larger than the dogfood pass.
- `crates/fanalor-player/web/test/courtyard.mjs` was not run locally
  for 161 (no browser in the container); CI's web job runs it.
- `format::to_text` now writes entities in id order (161), so a prefab
  saved from the editor passes `cargo xtask migrate --check`; check an
  editor save-as-prefab round trip in 162's editor pass.

Known issues seen on the way (not stage work; see "0.5.1" below):

- **`new-game` takes a name the workspace already uses.** It refuses
  reserved names (`new_game/reserved.rs`) but not an existing package's
  (`new-game courtyard` would clash at build time, not at once).
- **Benchmarks move with code layout.** Linking courtyard into
  `fanalor-bench` (160) moved `replication3d/encode-diff-postcard` by
  25–37 % with fewer instructions counted (callgrind); its threshold is
  40 % now (d150). Stage 155 saw a 51 % move from a CGU split.

Open question for the user (not done): `codegen-units = 1` or LTO in
the workspace `[profile.release]`. Both layout moves above would shrink;
release builds get slower.

## Stage 162 findings (games, web, benches)

Branch `feature/3d-162-games` (one of 162's two halves; the editor
through the bridge and the 2D screenshots are the other's).

**Played, headless** (lavapipe, `FANALOR_REQUIRE_GPU=1`): `cargo test`
of `courtyard`, `fanalor-platformer` and `arena` (all green before and
after); throwaway harnesses, not committed, over `Headless` with the
logger on: courtyard alone (walk, run, tag, look: half a minute of keys),
hosted (a listen server through `Session::Host` on real UDP, the lobby
readied and started, both ends drawn) and a dedicated server with two
clients (in memory, 20–120 ms; and `tests/server.rs`'s
`courtyard-server` process over UDP); the platformer's first level for
30 s of running and jumping, its pause menu; arena's match with the log
on; the `character` example's level driven by its keys. Screenshots of
each end looked at.

**Fixed** (each with a test):

- A client's copy of a replicated prefab lost its children — every
  courtyard player's model was drawn under the floor on a client
  (`fanalor-replication`'s spawn; `client::spawn` unit test, and
  courtyard's lobby test checks each player's parts on both clients).
- The courtyard's door and crates were within interest; the door is 21 m
  from the spawn, so a client's doorway stood open. Always relevant now
  (lobby test: door and crates on both clients).
- The `character` example's clips scaled its body: its collider pushed
  into the crate, lost the floor and replayed the landing squash. A
  `Look` child takes the clips (`fanalor-core/tests/character_example.rs`).
- Every game warned `no strings for en` at start (no game ships a
  table); a missing table is `info` now. Not tested: a log level.

**The 161 known limit, measured** (decision 161 has the numbers): a
predicted player pushing a crate is corrected by at most a tick of its
own speed (3.5 cm walking, 8.8 cm running), always forward, stalling on
5–14 % of the push's frames; hosted and dedicated alike. Reads as an
uneven pace, not a bug: smoothing it is **Not yet** (3d-overview).

**Web** (`cargo xtask dist --web`, `wasm-bindgen` 0.2.126): the sandbox
22 066 449 bytes / 6 556 065 gzipped (`docs/WEB.md` said ~20 / ~6 MB,
measured at 148: +10.7 % since, stages 149–161), courtyard 22 559 412 /
6 681 711, platformer 22 577 379 / 6 673 075, arena 22 481 924 /
6 659 407. All four build; `dist` packs courtyard's and arena's servers
beside them. WEB.md updated. The Chromium tests were not run (no browser
here).

**Benchmarks** (the CI job's way: base `19ded7f` and head built in one
target, head touched, three interleaved rounds, best of each): 47 ok,
`tilemap/cached` faster, three flagged on a machine at load 8–10 (the
other half building beside it). Rerun four more interleaved rounds each:
`shadows3d/fit-cast/10k` +2 % and `batch/upload/100k` −16 % (noise);
`physics3d/pile/1k-bodies` +19 % best-of, but its per-run medians
overlap (base 3.97–6.32 ms, head 4.73–5.91 ms) and the head's own spread
is 19 % against a 15 % threshold — no code it runs changed. CI's quiet
runner decides. `courtyard_frame` headless 113.1 → 112.8 ms, GPU 116.4
→ 105.5 ms (lavapipe, 640×360).

**Seen, not changed**: alone, the courtyard logs the player as "the
server" (`the server's tag 0 misses`) — `PeerId`'s `Display`, every
game. The commit `fix(replication): keep prefab children on server id`
has a 51-character subject (one over); not amended, per the rules.

## After 0.5.0: the plan the user agreed

Specs are written before each release, after a look at Godot, Unity,
Unreal and Bevy, and shown to the user for approval before any stage
starts.

- **0.5.1 — debt.** Touch controls and a jump in
  the 3D template; `new-game` refusing an existing package name; mesh
  colliders from a model working headless; the release-profile decision
  above.
- **0.6 — cleanup, animation, 3D editor, 2.5D interaction** (~9 stages):
  remove 0.4's deprecated aliases and review the public API; IK, ragdolls,
  events on clips; 3D snapping, 3D prefab editing, asset thumbnails;
  clicks on 3D surfaces and world-space UI.
- **0.7 — visual quality** (~5 stages): post-processing (bloom, AO,
  tonemapping), decals, 3D particles.
- **0.8 — big worlds** (~7 stages): 3D navmesh, LOD, occlusion culling,
  terrain.

## Building in the container

Build with `CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_INCREMENTAL=0`:
the container's disk is a fixed allowance and a full debug `target/`
filled it once.

- Two worktrees building at once each need their own `CARGO_TARGET_DIR`.
  Cargo keys workspace-crate artifacts by relative path and judges
  freshness by mtime, so a shared target hands one tree the other's
  build. When switching trees in one target, touch the sources
  (`git ls-files -z | xargs -0 touch`).
- Stale builds pile up under `target/debug/build/<pkg>/<hash>`: keep
  the newest hash directory per package and delete the rest when space
  runs low (a stage's merge with main can leave 10–25 GB behind).
  `target/release` and `target/wasm32-unknown-unknown/release` are
  caches that can go too.
