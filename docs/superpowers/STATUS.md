# After 0.5.0 — where to pick up

Working file. It holds what is next and what the user still has to
decide; what 0.5 built is in `CHANGELOG.md`'s `[0.5.0]`, the README's
roadmap rows 132–163 and `docs/decisions/` (the 3D design is
`3d-overview.md`, stage 162's pass is decision 162). Rewrite it when 0.5.1
starts; delete it when nothing here is open.

## 0.5.0: done

Stages 132–163 are built, reviewed and merged (PRs #168, #174–#180,
#182–#184, #186, #187, #190, #191, and #189 and #181 for CI on the way);
stage 163 is the release branch `release/0.5.0`, with the guide, the
changelog, the overview and crate tables, and the version bump. The tag
and the GitHub release are the user's.

## Next: 0.5.1, the debt

Specified: `docs/superpowers/specs/0.5.1-debt.md` (stages 164–172), approved by the user on 2026-12-09.

- ~~**`cargo xtask new-game` takes a name the workspace already uses.**~~
  Done in stage 169 (decision 169): it refuses the workspace's packages,
  libraries and binaries, `Cargo.lock`'s packages, the template's
  dependencies, and cargo's and Windows's forbidden names.
- **The 3D template on a touch screen and a jump.** The engine's map
  gives the bottom-left stick only left and right and the 3D map binds no
  touch to the looks, so a phone strafes but neither walks forward nor
  turns; neither template jumps (decision 159).
- **A model's mesh colliders headless.** They are built with a device, so
  a headless server refuses them, said once; the courtyard's level
  collides by boxes in the scene instead (decisions 149, 160).
- **The editor's game view passes no cursor position** to a playing game:
  one that aims at the cursor does not work in the editor; mouse look
  does (decisions 151, 162).
- **Seen by stage 162, not changed** (decision 162):
  - In edit mode a HUD button shows its `Sprite2D`'s own colour, its face
    written only while the game runs: the platformer's white Save and
    Fullscreen buttons read as blank boxes, white text on white. 0.4.0
    does the same.
  - ~~Alone, a game logs its player as "the server" (`the server's tag 0
    misses`) — `PeerId`'s `Display`, every game.~~ Stage 169:
    `Net::who`, through which the courtyard and the arena log.
  - The Scene menu's Spawn items are 2D only; 3D entities are under the
    hierarchy's Create ▸ 3D.
  - Debug builds log egui's "widget rect changed id between passes" as
    hierarchy rows reorder during play.
- **A lost GPU device panics on the web.** On the live courtyard page,
  Chromium with WebGPU on SwiftShader through ANGLE, no Vulkan, lost its
  device ("the GPU device was lost (Destroyed)"). The next frame's
  `create_buffer_init` (`Mesh2D::batch` from `SpriteBatch::upload`) then
  panicked inside wgpu's WebGPU backend, which unwraps. A real tab can
  lose its device the same way: a driver reset, or a backgrounded tab on
  mobile. After a loss the engine should stop drawing and say so, or
  recreate the device, instead of panicking. With the harness's flags
  (Vulkan SwiftShader) the same page drew without error.
- **The courtyard's TV test failed once in CI.** On PR #195's first
  ubuntu run (run 48321398486), `games/courtyard/tests/tv.rs` read the
  screen's middle as `0% court green, then 0%; 0 of 6400 pixels
  changed`, in 0.42 s. Every other run (main, #196, the re-run, locally
  on lavapipe) reads `96%, then 98%; 70 changed`. The same job's
  `screenshot.rs` matched its reference exactly, so the GPU was there:
  the TV's render texture, or the camera moved onto it, was not drawn
  that once. Find out why before trusting the test's green.
- **The bench job's segfault** (main, run 48276877168): the base binary
  crashed mid `courtyard_frame/gpu` and did not reproduce locally (Mesa
  25.2 vs CI's 26.2.4). The job now keeps a core and prints every
  thread's backtrace on a crash (#193); read it if it happens again.
- **The release profile**: decided — shipped builds use a `dist` profile
  (fat LTO, one codegen unit), `--release` keeps the defaults (d154).
- **Pages rebuilds only what changed**: each hosted game's web build is
  cached under a hash of its inputs (#196). Check the first push that
  changes only the site: no game should build.

## Open questions for the user

- **The web build's size.** 0.5's spec wanted it within what
  `docs/WEB.md` recorded; stages 149–161 grew the sandbox build +10.7 %
  raw and +10.9 % gzipped since stage 148 (22 066 449 / 6 556 065 bytes
  at 162). `docs/WEB.md` records the new size. Accept it, or set a budget.
- **`codegen-units = 1` or LTO** — answered (d154): fat LTO with one
  codegen unit in a `dist` profile, which `cargo xtask dist` builds with
  (wasm −7.4 % gzipped, the player −16.5 % stripped, about 7 % faster);
  `[profile.release]` and the benchmarks keep the defaults, and the 40 %
  threshold stays, since the suite's noise did not go (d150, "The release
  profile, measured").

## After 0.5.1: the plan the user agreed

Specs are written before each release, after a look at Godot, Unity,
Unreal and Bevy, and shown to the user for approval before any stage
starts.

- **0.6 — cleanup, animation, 3D editor, 2.5D interaction** (~9 stages):
  remove 0.4's deprecated aliases and review the public API; IK, ragdolls,
  events on clips; 3D snapping, 3D prefab editing, asset thumbnails;
  clicks on 3D surfaces and world-space UI.
- **0.7 — visual quality** (~5 stages): post-processing (bloom, AO,
  tonemapping), decals, 3D particles.
- **0.8 — big worlds** (~7 stages): 3D navmesh, LOD, occlusion culling,
  terrain.

## How a release is built

Carried over from 0.5's spec, which is deleted now that its decisions are
in `docs/decisions/`.

- **A spec per release** in `docs/superpowers/specs/`: goal, non-goals,
  the rules every stage follows, the stages with their acceptance points,
  and how they are executed. Deleted once the release ships and every
  decision in it is a file in `docs/decisions/`.
- **Each stage ends with**, in the tree: code and tests, every acceptance
  point a test with a number in it (a tolerance, a pixel, a millisecond);
  its decision `docs/decisions/NNN-slug.md` with its ARCHITECTURE.md
  index line and a **Not yet** list, and the overview edited when the
  stage is 3D; a README roadmap row; the guide chapter updated (new
  `<!-- ci -->` blocks pass `cargo xtask guide`); inspector, file-format
  and registry support for every authored component, `docs/MCP.md` when a
  tool or a bridge command changes; a `fanalor-bench` suite for a new hot
  path; every new field `#[serde(default)]` and `cargo xtask migrate
  --check` clean; `docs/WEB.md` when the web build's abilities change;
  `cargo fmt`, the touched crates' tests and workspace clippy clean.
- **Execution**: one stage at a time, in order. An implementer builds it
  and commits; a reviewer starting cold reviews its commits against the
  spec, the decisions and CLAUDE.md; findings go back to the implementer;
  then the next stage. Mechanical stages suit a cheaper implementer,
  stages that design under uncertainty the strongest (CLAUDE.md, "Models
  and delegation").
- **Stops**: a stage whose robust version turns out much larger than the
  spec says stops and asks rather than cut a corner or grow.
- **Sizing**: a stage is one implementer session; one that will not fit
  splits at a named seam with a letter suffix (`153a`, `153b`), and its
  README row follows.
- **A dogfood pass** before each release plays everything together, as
  stages 130 and 162 did.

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
