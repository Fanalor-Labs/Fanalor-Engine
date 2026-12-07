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
