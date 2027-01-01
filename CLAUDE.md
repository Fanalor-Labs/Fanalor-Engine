# CLAUDE.md

Fanalor Engine — a Rust game engine on `wgpu` + `winit`.

On demand (do not preload every task):
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — principles, layers, crate boundaries, and the
  index of `docs/decisions/` (one decision per file) and `docs/api-notes/`
  (one file per library)
- [docs/CONVENTIONS.md](docs/CONVENTIONS.md) — the full rules: names, folders,
  modules, dependencies, errors, logging, lints, tests, git; the mechanical
  ones checked by `cargo xtask conventions`
- [docs/RELEASE.md](docs/RELEASE.md) — how a version ships: the release
  checklist issue, each step, `cargo xtask release-check`

## 2D and 3D are parallel subsystems

3D is a second subsystem **beside** 2D in the same engine and the same
`World` — Godot's shape (docs/decisions/3d-overview.md, "3D: a parallel subsystem";
built in 0.5, grown in 0.6, each stage's detail in the decision its table names). The
user decided it; do not reopen it.

- **Shared** (one of each): the ECS and `World`, `SceneId`/`Name`/`Parent`,
  assets and hot reload, scenes, prefabs and the component registry, the
  editor shell (hierarchy, inspector, undo, play mode, MCP, bridge), audio
  components and the mixer, input, networking and replication, keyframes and
  the animator, UI and the HUD, and the marks with no geometry in them
  (`PhysicsMaterial`, `CollisionLayers`, `Sensor`, `Replicated`, …).
- **Separate** (one per dimension): `Transform2D`/`Transform3D`,
  `Camera2D`/`Camera3D`, 2D/3D physics and their bodies and colliders,
  `Sprite2D`/`Sprite3D`, the editor's 2D/3D scene view, the 2D painter's-order
  pass / the 3D depth-tested pass, 2D/3D lights.

Rules:

- **2D is never 3D with z = 0.** `Vertex2D::position` is `[f32; 2]`; the 2D
  pass has no depth buffer (`depth_stencil: None`), draw order decides
  coverage; `Transform2D` is `Vec2` + angle. `sort_order` is 2D-only — 3D
  sorts by depth and has none. (`Mat4`/`Vec3` in `View2D` exist because WGSL
  wants a 4×4 uniform, not as a third dimension.)
- **Do not bend 2D for 3D or 3D for 2D.** A system both use is generic over
  both — a trait or a two-variant enum — never a 2D type widened until it
  can hold the 3D one.
- **No speculative scaffolding.** A type, field or crate appears in the stage
  whose code uses it: no depth attachment "ready for later", no unused axis,
  no empty crate from the plan.
- **Names** (3d-overview.md, "Naming"): a component whose other-dimension twin
  exists is suffixed on both sides (`Collider2D`/`Collider3D`); a 2D
  component with no twin keeps its name until one lands (`Tilemap`); a new 3D
  component always carries `3D`; shared ones have none (`AudioSource`).
  Uppercase `D`. Do not name a 2D concept after an axis it is not (no `z`,
  `depth`, `z_index` in 2D). A registered component name is spelled only by
  its type's `NAME` const — never as a string literal — so a rename is one
  line plus a row in `format/migrate.rs`.
- **The 3D world**: Y up, right-handed, forward is −Z, one unit is a metre
  (glTF's convention). Cameras and lights look down their entity's −Z.
- **One frame**: shots by camera priority, 3D before 2D at a tie; a shot an
  earlier shot of the other dimension overlaps is an overlay and clears
  transparent; the HUD is drawn once, last, over everything.

## Commands

```sh
cargo run -p fanalor-editor                                  # launch the editor
cargo run -p fanalor-player -- assets/scenes/sandbox.ron      # run a scene, no editor
cargo build -p fanalor-editor -p platformer                 # editor + game, built together (game/stamp.rs)
cargo run -p fanalor-editor -- --game platformer.build.ron    # the editor playing the game
cargo test -p platformer --test hot_reload -- --ignored     # hot reload end to end (slow)
cargo xtask dist                                            # package build.ron into dist/
cargo xtask dist --web                                      # the same for the browser (docs/WEB.md)
cargo xtask dist --android                                  # an APK for a phone (docs/ANDROID.md)
cargo xtask dist --android-emulator                         # the same game for the emulator on a PC
cargo xtask new-game my-game [--3d]                         # a game crate in games/ (docs/decisions/d110-a-new-game-is-a-crate-in-the-engines-workspace.md, stage 78)
cargo xtask new-game my-game --standalone ../my-game [--3d] [--engine-path .]  # a game in a repository of its own, the engine by tag (stage 184)
cargo run -p fanalor-hub                                    # Fanalor Hub: create, open, upgrade standalone projects (stage 185)
cargo run -p courtyard                                      # the 3D sample: third person, click for mouse look
cargo xtask guide                                           # run docs/guide's <!-- ci --> blocks, as CI does
cargo xtask pack-atlas <folder>                             # PNGs into one sheet + .atlas.ron (stage 95)
cargo xtask bench [--compare FILE]                          # benchmarks, bench profile (thin LTO); regression check (stage 107)
cargo xtask migrate [--check]                               # scenes, prefabs, clips to the current format (stage 132)
cargo xtask conventions                                     # docs/CONVENTIONS.md's mechanical rules (d157)
cargo xtask release-check [--version X.Y.Z]                 # a release's mechanical checklist, pass/FAIL per file:line (docs/RELEASE.md)
cargo xtask changelog check                                 # the changelog's fragments, release files and index (CI, every PR)
cargo xtask changelog release X.Y.Z [--date YYYY-MM-DD]     # fragments into changelog/<major>.x/<major>.<minor>/X.Y.Z.md
cargo xtask changelog guard origin/main                     # this branch edits only its own new fragments (CI, every non-release PR)
cargo run -p fanalor-server -- scenes/sandbox.ron            # a scene served headless (UDP 7777, WS 7778)
cargo run -p arena -- --host                                # networked sample; --join udp://HOST:7777 to join
cargo run -p arena --bin arena-server -- --asset-root games/arena/assets  # its dedicated server
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings       # must be clean
cargo fmt --all
```

Before calling work done: `fmt`, then tests (and clippy) **scoped to what
changed** when possible, then `cargo xtask conventions`; full workspace
clippy when touching shared surfaces or before a PR. The editor and the
player both have an infinite event loop — launch detached, check the log,
kill it; never run one in the foreground.

## Layout

```
Cargo.toml           virtual manifest — workspace members + shared dep versions
CHANGELOG.md         the changelog's index: one line per release, its file and tag
changelog/           a file per release (0.x/0.5/0.5.1.md); unreleased/<topic>.md, a fragment per PR
assets/              runtime assets (scenes, textures, fonts, audio, materials)
crates/
  fanalor-render/     GPU layer: device, surface, passes     — owns wgpu
  fanalor-audio/      mixer, decoding, output device         — owns cpal+symphonia
  fanalor-core/       platform layer: event loop, window     — owns winit
  fanalor-net/        datagram transports, connections       — owns tungstenite
  fanalor-gltf/       glTF bytes into model data             — owns gltf+bevy_mikktspace
  fanalor-replication/  snapshots/deltas, interpolation, prediction
  fanalor-editor/     the editor: a library (`fanalor_editor::main`) + its binary
  fanalor-player/     the player binary: runs a scene, no editor linked
  fanalor-build/      a game's build tasks (dist, migrate, pack-atlas) and the new-game templates
  fanalor-hub/        Fanalor Hub: the window that creates, opens and upgrades a game's own project
  fanalor-server/     the dedicated-server binary + the library a game's server uses
  fanalor-bench/      benchmarks of the hot paths, the regression comparer
  xtask/             repo tasks (`cargo xtask dist`), not shipped; game tasks come from fanalor-build
games/
  platformer/        sample game crate: a library the editor loads, a binary that ships
                     (`cargo xtask new-game` makes more, from crates/fanalor-build/template/)
  breakout/, dodge/  two more sample games (physics events; timers, tweens, sensors)
  arena/             networked sample: client binary + `arena-server`, native and web
  courtyard/         3D sample: third person, ragdolls, world UI, hosted + `courtyard-server`
docs/                ARCHITECTURE.md (+ decisions/, api-notes/), CONVENTIONS.md, MCP.md, WEB.md, ANDROID.md,
                     RELEASE.md (+ release-check.ron, the check's data; the release also
                     attaches Fanalor Hub via .github/workflows/hub-release.yml),
                     guide/ (the user guide; its <!-- ci --> blocks run in CI)
```

## Hard rules

- **No `src/` at the workspace root.** The root manifest is virtual.
- **Only `fanalor-core` depends on `winit`. Only `fanalor-render` depends on
  `wgpu`. Only `fanalor-audio` depends on `cpal` and `symphonia`. Only
  `fanalor-physics3d` depends on `parry3d`. Only `fanalor-gltf` depends on
  `gltf` and `bevy_mikktspace`.** Other crates use the re-exports. If a
  change would make `fanalor-render` import `winit`, the design is wrong —
  pass a `wgpu::SurfaceTarget` instead.
- **No ECS, scene-graph or engine-framework crates.** Writing those in-house is
  the point. Leaf libraries (math, serde, physics, `egui`) are fine.
  `egui-wgpu` is unusable (pinned to wgpu 29); use
  `fanalor-render::egui_backend`.
- **A PR with a user-visible change adds a changelog fragment under
  `changelog/unreleased/<topic>.md`** (the branch's topic; Keep a
  Changelog `###` sections of `- ` entries, Breaking ones under Changed as
  ``- **Breaking, `crate`:**``); it never edits another PR's fragment or a
  release's file, nor `CHANGELOG.md`'s list — `cargo xtask changelog
  release` does. CI's `changelog guard` fails otherwise, unless a commit
  carries a `Changelog-Edit: <path> <why>` trailer
  (docs/decisions/d156-the-changelog-is-a-file-per-release-and-a.md).
- **All versions live in root `[workspace.dependencies]`**; members use
  `dep.workspace = true`. Never pin a version inside a member crate.
- **New crates only when there is code for them.** Do not scaffold empty crates
  from the planned list in ARCHITECTURE.md.
- No `unwrap()` outside tests. `expect("why this cannot fail")` when the
  invariant is real. Libraries log via `log`, never `println!`; printing is
  for a binary's own output, build scripts, examples and tests.
- Every public item has a doc comment: each library crate sets
  `#![warn(missing_docs)]`, so clippy `-D warnings` fails on one missing.
- **One concept per file, one responsibility per folder.** Split a module into
  a directory around ~300 lines or a second concept — past 400 lines of code
  (comments, blanks and tests aside) it must split, and `cargo xtask
  conventions` fails it; prefer `foo.rs` + `foo/`
  over `foo/mod.rs`. If describing a file needs "and", it is two files. Do not
  pile subsystems into `fanalor-core` / `fanalor-editor` just because wiring lives
  there. Split *before* growing an oversized file, in a move-only commit.
- **Robust by default.** No hardcoded values the engine will need as parameters,
  no special case when the general case is the same work, no silent failure,
  no one-caller data structure when a second caller is already planned. Handle
  empty / resized / despawned when writing the code. If the robust version is
  much larger, say so and ask.

## Verify graphics and audio APIs, do not recall them

`wgpu` 30, `winit` 0.30, `egui` 0.35, `cpal` 0.18 and `symphonia` 0.6 all
differ from most training data and tutorials. Before writing **GPU, editor UI
or audio** code:

1. Query **Context7** (MCP), or
2. Read vendored sources under `~/.cargo/registry/src/index.crates.io-*/`.

Record lasting API findings in `docs/api-notes/<lib>.md` (a new library gets
its own file and a line in ARCHITECTURE.md's index). Colour space: sRGB can
be applied in texture format, sampler, and shader — double conversion darkens
mid-tones; rules live in
`docs/decisions/d003-egui-for-the-editor-ui-with-our-own-wgpu-backend.md` and
are pinned by `crates/fanalor-render/tests/headless_egui.rs`.

## Look it up before inventing it

- Uncertain API / colour-space / crate behaviour → Context7 or vendored source
  (GPU/UI paths above).
- Important design already solved elsewhere (camera, hot reload, undo, gizmos,
  ECS storage, …) → check Unity / Unreal / Godot / Bevy, then adapt to our
  layering on purpose. Say why their shape fits or does not. A lasting
  decision is a new file, `docs/decisions/NNN-slug.md` (`NNN` the stage's
  number, or the next `dNNN` when it belongs to no stage), plus its line in
  ARCHITECTURE.md's index, in order; a 3D change also edits
  `docs/decisions/3d-overview.md`.

Do **not** run a web/engine survey for routine local fixes.

## Models and delegation

**Prefer Opus for architecture** (crate boundaries, ECS storage, render graph,
unsafe, unknown-cause debugging). **Prefer a cheaper model for mechanical
execution** when the shape is already decided.

Delegation via `cursor-orchestrator` (Grok in an isolated worktree) is
**optional**, for parallel or mechanical slices — not mandatory on every task.
Built-in Agent is fine when orchestrator is absent or overhead is not worth it.

If using orchestrator:

```
mcp__cursor-orchestrator__spawn_agent
  repo:   "Fanalor-Engine"              # under ORCH_REPOS_ROOT = D:\Proyectos
  model:  "cursor-grok-4.5-high"       # -medium mechanical; -low search
  mode:   "full"                       # Windows: ask | full only
  prompt: <full briefing — agent starts cold>
```

Review `get_job_diff` before `apply_job`. Subagents may commit / amend their
own HEAD only — no rebase, reset --hard, force-push, or plumbing
(`hash-object`, `commit-tree`, …). Verify claims with `git log`, not the report.

Brief subagents with paths, acceptance check, and hard rules: 2D and 3D
parallel (never 3D with z = 0, no scaffolding), `winit` only in core,
`wgpu` only in render, workspace versions, no `unwrap()` outside tests,
one concept per file.

## Plugins and skills

Use when they help; **do not ritualize every task**:

| Tool | Use it for |
| --- | --- |
| **context7** | Current `wgpu` / `winit` / `egui` docs before GPU/UI code |
| **cursor-orchestrator** | Optional delegated work in an isolated worktree |
| **superpowers** | New subsystems / unknown bugs: brainstorm → plan → TDD → verify. Skip for small local fixes |
| **security-guidance** | Take findings seriously on asset load / deserialization |
| **claude-md-management** | `/revise-claude-md` when this file drifts |
| **caveman** | Default terse register (below) |

**caveman is the default register.** Terse, no filler; full technical substance
in code, APIs, errors, commit messages. Off only if the user says
"stop caveman" / "normal mode".

**Superpowers:** use for new features/subsystems and unknown-cause bugs. Skip
approval gates (go spec → plan → implement; report at the end). Ask open
questions up front when the answer changes the work. Do **not** invoke the
full skill chain for a one-file fix.

**Context7** is a lookup, not a store. Persist findings in `docs/api-notes/<lib>.md`
or a doc comment next to the code.

## Session hygiene (tokens)

- Prefer short sessions: finish 1–2 plan tasks, then new chat or `/compact`.
- Avoid `Continua` on a huge context after a session-limit hit — start fresh
  with paths + task id instead.
- Do not preload `docs/decisions/` / skill files unless the task needs them;
  ARCHITECTURE.md's index says which file holds what.
- Superpowers specs/plans are working files. Delete them once the feature is
  in the tree and the decision is in `docs/decisions/`.

## Git

Branch off `main`: `feature/<topic>`, `fix/<topic>`, `refactor/<topic>`,
`perf/<topic>`, `docs/<topic>`, `ci/<topic>`; a release is `release/X.Y.Z`
(the full list: docs/CONVENTIONS.md, "Git"). Never commit straight to
`main`; open a PR.

[Conventional Commits](https://www.conventionalcommits.org/), scope = crate
without the `fanalor-` prefix, subject imperative and ≤50 chars:

```
feat(render): add render pipeline and WGSL shader loading
fix(core): skip redraw while the window is minimised
```

Commits are authored as the maintainer (the repo's git config): no
`Co-Authored-By` or session trailers, and no "Generated with" footer in
PR bodies.

Do not commit, push, or open a PR unless asked.
