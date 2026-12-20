# After 0.5.3 — where to pick up

Working file. It holds what is next and what the user still has to
decide; what 0.5.3 fixed and added is in `changelog/0.x/0.5/0.5.3.md` and
the README's 0.5.3 paragraph, what 0.5.2 fixed in
`changelog/0.x/0.5/0.5.2.md`, what 0.5.1 built in
`changelog/0.x/0.5/0.5.1.md`, the README's roadmap rows 164–172 and
`docs/decisions/` 164–172 and d155–d159. Rewrite it when 0.6 starts;
delete it when nothing here is open.

## 0.5.3: done

A patch with no stages, merged as #216 (`cargo xtask conventions` and
`docs/CONVENTIONS.md` read against the tree, decision d157; the sample
platformer's package renamed `platformer`), #217 (a lost GPU device made
again with every store, decision d158), #218 (a HUD size from the
game's tick and the options screen's slider, decision d159), #219
(`new-game` refuses Rust's keywords and built-in crates, decision 169), #220
(the courtyard's lobby laid out for a phone, its pad line, decision 171)
and #221 (a touch zone's finger is never the UI pointer, decision
170a). The release PR, from `release/0.5.3`, is the version bump, the
changelog, the site, these docs and the wasm sizes; its body holds the
lighter pass (no decision, as a release with no stages has none). 0.5.3
breaks no API: every change to the engine's is an addition, as d158 and
d159 chose for a patch.

**By hand, the user's:**

- **The tag `v0.5.3`** on the commit whose CI on `main` is green, bench
  included, and the GitHub release on it (short Spanish notes drafted
  with the release; the full list is `changelog/0.x/0.5/0.5.3.md`).
- **The phone, for 0.5.3** — none of its phone items is tried on a real
  phone yet. On the Android phone (Brave, as on 2026-12-13) and an
  iPhone in Safari:
  - *the lobby on a phone* (decision 171's checklist, item 8): a local
    build of the networked courtyard, a `courtyard-server` on the LAN and
    the phone at `?join=ws://HOST:7778` (the hosted page plays alone and
    shows no lobby): the room whole in landscape and in portrait and
    turned between; Ready and Start pressed by a thumb at once, the names
    readable; Leave, then the menu whole too (its fields take a tap but
    raise no keyboard — known);
  - *the pointer against the stick* (decision 170a), on that lobby: a
    thumb put down in the stick's bottom-left quarter and slid over the
    menu's or the room's buttons presses and highlights none of them; a
    tap on a button there presses it once; a second finger taps a button
    once while a thumb holds the stick; a tap off the name field ends the
    typing and steers nothing;
  - *the pad line* (171's item 9), on a desktop or a pad paired to the
    phone: the first stick push or button turns the help line to the
    pad's, a key turns it back, a touch to the touch line.
- **The HUD size slider** (decision d159) by a person, on a desktop: the
  platformer's pause menu (Escape or a pad's Start), Options, Display —
  the HUD grows and shrinks at once, and the size is back on the next
  run. A phone cannot open that menu by touch, and its landscape screen
  overflows the options panel at 100 % already (d159's Not yet).
- **The phone, still open from 0.5.2** — Android done (2026-12-13, the
  hosted site in Brave, everything works). An iPhone in Safari has to be
  tried at all, on the hosted page: each game's box whole in portrait and
  in landscape, under the header (no Fullscreen button, by design); the
  HUD readable at its shrunk size (about 0.72 on a landscape phone, 0.5
  in the letterboxed web demos); the courtyard's footsteps over the
  fountain; breakout's bricks breaking on every hit; decision 171's
  checklist items 1–6 for the courtyard. Not on the hosted page, so not
  tried on any phone yet: the networked courtyard (171's item 7, a
  `courtyard-server` on the LAN beside a desktop player) and the
  templates' phone controls (decision 170b).
- **A real GPU's loss** (decision d158): the windowed recovery was
  checked by hand under Xvfb on llvmpipe only, with a throwaway patch
  destroying the device; a real driver reset (a Windows TDR) under the
  editor and the player has not been tried.

## Next: 0.6

Approved by the user on 2026-12-14, every recommendation taken, nothing
cut: `docs/superpowers/specs/0.6-animation-and-interaction.md` — stages
173a–184, 15 sessions (the plan's 11 with the dogfood, plus the API
policy, a second ragdoll and world-UI session each, and a world drawn on
its own for in-context prefab editing and prefab thumbnails). Its
"Decided with the user (2026-12-14)" records 17 choices; its
"Execution" runs the stages up to 3 at a time in 6 rounds. **Round 1 —
173a, 174 and 175 — is next.** The plan agreed (below) gives its
scope; 0.5.1's spec put two more items there, both in it (173a, 174):

- **The courtyard's level as mesh colliders**, with a collision-mesh
  naming convention (`-col`, `UCX_`). Stage 172 tried it: a copy of the
  courtyard with `colliders: Mesh` on `level.glb` and its floor box taken
  out held two players on `courtyard-server` (decision 172), so the
  engine side holds; what is left is the convention and the scene.
- **Removing 0.4's deprecated aliases** (`#[deprecated(since = "0.5.0")]`
  in `fanalor-physics2d`, `fanalor-render` and `fanalor-scene`).

## Carried Not yets

Each is in its decision's **Not yet**; these are the ones a user is
likely to meet.

- **UI scaling** (decisions d155, d159): the options panel does not fit
  every screen — the HUD size slider stops at 115 % for a 1280 × 720
  window, and a phone's 540-point landscape screen overflows it at
  100 % already. (`UiSettings`, a file beside `Settings`, was folded
  into `Settings::ui_scale` by 0.6's stage 173a.)
- **The changelog** (decision d156): the site's changelog pages and the
  GitHub release notes are written by hand from the release's file; a
  fragment's words are checked only by a reviewer; a backport (a 0.5.4
  after 0.6.0) is refused by `changelog release` and written by hand.
- **A lost device** (decisions 165, d158): a loss during the stores'
  rebuild, after the new device's first poll, panics on the strict
  headless device (only a loss before the install is pinned), and the
  poll that first meets a driver's own loss can still panic inside wgpu;
  a lost WebGL2 context (`webglcontextlost`) is not handled (no callback
  in wgpu's GL backend); the windowed recovery path has no test (no test
  drives the winit loop); a GPU emitter's particles, a pick in flight
  and a render texture's last picture start over; the thumbnails'
  order after the models' images is pinned by no test.
- **Models** (decision 166): loading off the frame thread; a server
  still copies a model's embedded images and charges them to
  `Limits::image_bytes`, so a heavily textured model can be refused on a
  server for images it never draws; a refused `install_images` waits for
  the file to change.
- **The editor's game view** (decision 167): a finger is still read in
  the window's pixels; paused or on the scene view `Input::screen` is the
  window's size; a game's saves go to the editor's folder. Started with
  `--game` and no scene, the editor opens an empty scene, not the game's
  first scene (decision 172), and Fanalor Hub opens every project so
  (decision 186: the game names its first scene in code, not in
  `build.ron`).
- **Names** (decision 169): a client calls a listen server's own player
  "the server", seen again in stage 172's logs; a peer's name is a
  number, not its lobby name.
- **Touch** (decisions 170a, 170b, 171): no on-screen drawing of touch
  controls (an engine control component was 0.5.1's non-goal); the UI's
  pointer is one finger, so two buttons are not pressed at once; the
  courtyard's lobby's text fields cannot be typed in on a phone's
  browser — winit 0.30's web backend raises no soft keyboard
  (`set_ime_allowed` does nothing there), so a phone joins by `?join=`
  and presses the room's buttons; the 2D template's camera does not
  follow and its floor ends; no short hop, buffered jump or coyote time.
  A finger cannot press a world panel (`UiPanel3D`) inside a touch zone:
  the zone takes it (decision 179b), so the courtyard's door panel is
  pressed by touch only in the screen's free top-left quarter
  (decision 186).
- **Conventions** (decision d157): one concept per file, names, the
  dimension suffixes, the error shape and comments that explain why are
  a reviewer's; `print` and `unwrap` are read line by line, not as
  syntax, so a macro that prints or an `unwrap` behind a helper is not
  seen; integration tests over 400 lines are unchecked.
- **Benchmarks and code layout** (decisions d150, d157): a move-only
  split of `fanalor-physics2d/src/continuous.rs` made CI's
  `lag/record/100-entities` 15 % slower on the runners' CPU twice, a
  code-layout effect in the default release build, so the split was
  undone and the file stays at 402 lines; the regression check measures
  the linker as well as the engine (below).
- **CI** (decision 164): `fanalor-render`'s and `fanalor-core`'s
  headless GPU tests run in CI before lavapipe is installed and skip
  there (the courtyard's frame tests draw); only the sandbox player's
  wasm has a size budget, and `wasm-opt` is not run; CI's Mesa comes
  from the kisak-mesa PPA until the runner image ships 26.3 or later,
  when the PPA goes and the version check stays.
  The web test `pointerlock.mjs` failed once on WebGPU beside a second
  Chromium and passed alone three times (decision 186): load-dependent.
- **Fanalor Hub** (decisions 185, 186): Open starts the editor on an
  empty scene (above); the Hub is an `App` and opens an audio stream and
  reads an input map, sorting layers and render settings it never uses.

## Open questions for the user

Answered on 2026-12-14 with the 0.6 spec's approval (its "Decided with
the user", items 1–3):

- **The benchmarks' sensitivity to code layout** — answered: the
  benchmarks build with `codegen-units = 1` and thin LTO (stage 173b).
- **An on-screen touch control** — answered: not in 0.6; games draw
  their own, an engine one goes with d159's panel for any screen.
- **Breaking changes in a patch release** — answered: from 0.6.0, 0.6.x
  patches keep the API (`#[non_exhaustive]`, constructors,
  `cargo semver-checks` in 173b); breaking changes wait for 0.7.

## After 0.5.1: the plan the user agreed

Specs are written before each release, after a look at Godot, Unity,
Unreal and Bevy, and shown to the user for approval before any stage
starts.

- **0.6 — cleanup, animation, 3D editor, 2.5D interaction** (~9 stages):
  remove 0.4's deprecated aliases and review the public API; IK, ragdolls,
  events on clips; 3D snapping, 3D prefab editing, asset thumbnails;
  clicks on 3D surfaces and world-space UI; the courtyard's level as mesh
  colliders with a collision-mesh naming convention.
- **0.7 — visual quality** (~5 stages): post-processing (bloom, AO,
  tonemapping), decals, 3D particles.
- **0.8 — big worlds** (~7 stages): 3D navmesh, LOD, occlusion culling,
  terrain.

## How a release is built

Carried over from 0.5's spec and kept through 0.5.1's; both specs are
deleted now that their decisions are in `docs/decisions/`. A patch of
fixes with no stages, as 0.5.2 and 0.5.3, has no spec: its pull requests
carry their changelog fragments, and the release assembles them.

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
- **Execution**: from 0.6 (decided 2026-12-14), independent stages run
  in parallel, at most 3 at a time, each in its own worktree, branch and
  `CARGO_TARGET_DIR`; the spec's "Execution" says which wait for which.
  Before its PR a stage merges `main` (never a rebase) and reruns its
  tests; PRs merge one at a time. For each stage, an implementer builds it
  and commits; a reviewer starting cold reviews its commits against the
  spec, the decisions and CLAUDE.md; findings go back to the implementer;
  then its PR. Mechanical stages suit a cheaper implementer,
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
