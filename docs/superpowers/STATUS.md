# After 0.6.0 — where to pick up

Working file. It holds what is next and what the user still has to
decide; what 0.6.0 built is in `changelog/0.x/0.6/0.6.0.md` (with
"Migrating from 0.5"), the README's 0.6.0 paragraph and roadmap rows
173a–186, and `docs/decisions/` 173a–186. Rewrite it when 0.7 starts;
delete it when nothing here is open.

## 0.6.0: done

Stages 173a–185, then 186's pass, merged one pull request each:
the 0.4 names removed and the HUD size in `Settings` (173a); the API a
patch keeps, CI's `semver` job and the `bench` profile (173b); a model's
collision meshes by name (174); events on clips (175); two-bone IK and a
look-at in 3D with `Game::late_update` (176); ragdolls simulated (177a)
and made from a skin (177b); clicks on 3D surfaces (178); UI panels in
the 3D world, drawn (179a) and pressed (179b); 3D snapping (180); side
worlds (181); a model's variant and a prefab edited in context (182);
asset thumbnails kept on disk (183); a game in a repository of its own
(184); Fanalor Hub (185); the dogfood pass (186, decision
`186-the-0-6-stages-played-together.md`). The release PR, from
`release/0.6.0`, is the version bump, the changelog with "Migrating from
0.5", the site in both languages with the share card redrawn, the docs
as built, SECURITY.md and the bug template. 0.6.0 breaks APIs, as a minor
before 1.0 may; from it on a 0.6.x patch keeps them (decision 173b).

Stage 186 (decision 186) played it all together — the workspace and
the editor's bridge suites on lavapipe, every sample and scene, the
networked games on real UDP, the courtyard's 0.6 script natively and in
Chromium, the editor over its bridge, Fanalor Hub, the web builds, the
guide — and built 0.5.3's games against 0.6 by "Migrating from 0.5":
the only errors were step 3c's struct literals. It fixed three bugs,
each with a test: the courtyard's camera turned under a free mouse (it
now reads `mouse_look_*` only while the cursor is held, as the 3D
template does), the editor greeted a game opened with `--game` and no
scene with the engine's 2D demo, and a standalone game's upgrade step
named `v0.7.0`. Against v0.5.3, of the 51 benchmarks both have none is
past its threshold, 8 are faster past it, and the sprite batch grew
+16.6 to +17.0 % (within its 25–40 % limits); the two builds' profiles
differ (decision 173b's bench profile), so a few per cent is the
linker's as much as the engine's. The web builds grew about 3.5 % (the
courtyard 23 420 728 bytes, 6 968 282 gzipped); CI's `web-size` read
the sandbox at 6 820 428 bytes against its 6 863 507 budget, kept, so
the next stage that adds to the player meets it.

**By hand, the user's:**

- **The tag `v0.6.0`** on the commit whose CI on `main` is green, bench
  included, and the GitHub release on it: short Spanish notes (a
  paragraph, then **Novedades**), the release's file linked at the tag
  (`…/blob/v0.6.0/changelog/0.x/0.6/0.6.0.md`), saying it breaks APIs.
- **Fanalor Hub on the release**: publishing it runs
  `.github/workflows/hub-release.yml`; check both archives
  (`fanalor-hub-v0.6.0-windows-x86_64.zip`,
  `fanalor-hub-v0.6.0-linux-x86_64.tar.gz`) are attached and its run is
  green. Then the Hub on a real Windows machine: New project on `v0.6.0`
  (the first build of the tag, not a path), Open, edit the game while
  its editor runs, Upgrade refused while the editor is open.
- **The plain standalone form on the published tag**: `cargo xtask
  new-game my-game --standalone ../my-game` with no `--engine-path`
  builds once `v0.6.0` exists (decision 184's Not yet: CI builds a
  standalone game by path only).
- **`cargo semver-checks`**, read on the release PR (decision 173b):
  its version 0.6.0 is the job's first real run, the release branch
  against its base on `main` (on the container a full run took 4 min
  21 s); a minor's release branch has no `v0.6.*` tag to compare with,
  and the job says so. The second half, a patch against the newest
  `v0.6.*` tag, first runs on a patch release after `v0.6.0` exists.
- **The phone** (RELEASE.md §4): the courtyard on the Android phone in
  Brave (as on 2026-12-13) and an iPhone in Safari, decision 171's
  items 1–7, now with 0.6's taps — the TV switched on by a tap (178),
  the door panel's Open and Close pressed by a thumb (179b; from the
  screen's top-left quarter, the right half being the look zone, decision
  186), a tagged
  player falling (177b); the templates' phone controls (170b). Still
  open from 0.5.2 and 0.5.3, as STATUS.md after 0.5.3 lists them:
  - *an iPhone at all*, on the hosted page: each game's box whole in
    portrait and landscape under the header, the HUD readable at its
    shrunk size, the courtyard's footsteps over the fountain, breakout's
    bricks breaking on every hit, 171's items 1–6;
  - *the lobby on a phone* (171's item 8): a local networked courtyard,
    a `courtyard-server` on the LAN and the phone at
    `?join=ws://HOST:7778` — the room whole in landscape, portrait and
    turned between, Ready and Start pressed by a thumb at once, Leave
    and the menu whole;
  - *the pointer against the stick* (170a), on that lobby: a thumb set
    in the stick's quarter and slid over buttons presses none; a tap
    presses once; a second finger taps once while a thumb holds the
    stick; a tap off the name field ends the typing and steers nothing;
  - *the networked courtyard* (171's item 7), a `courtyard-server` on
    the LAN beside a desktop player.
- **The pad line** (171's item 9), on a desktop or a pad paired to the
  phone: the first stick push or button turns the help line to the
  pad's, a key turns it back, a touch to the touch line.
- **The HUD size slider** (decision d159) by a person, on a desktop: the
  platformer's pause menu (Escape or a pad's Start), Options, Display —
  the HUD grows and shrinks at once, and the size is back on the next
  run, now kept in `Settings::ui_scale` (173a). A phone cannot open that
  menu by touch (d159's Not yet).
- **A real GPU's loss** (decision d158): the windowed recovery was
  checked under Xvfb on llvmpipe only; a real driver reset (a Windows
  TDR) under the editor and the player has not been tried — now with
  183's thumbnails, read back from disk after a rebuild.
- **The editor on a real GPU**: a 2D and a 3D project; 0.6's own —
  Create ragdoll on a skinned model, a variant from a model's tile, Open
  in context, the asset browser's thumbnails on a big folder, snapping
  (Ctrl+Shift drag, End, V).

## Next: 0.7

Planned, not specified: **0.7 is visual quality** — post-processing
(bloom, ambient occlusion, tone mapping), decals and 3D particles. Its
spec is written first, after a look at Godot, Unity, Unreal and Bevy,
and shown to the user before any stage starts. **0.8** is big worlds: a
3D navigation mesh, LOD, occlusion culling and terrain.

## Carried Not yets

Each is in its decision's **Not yet**; these are the ones a user is
likely to meet. 0.6 closed three of 0.5.3's: the thumbnails' order
after a rebuild is pinned (183, `headless/recovery_tests.rs`),
`continuous.rs` is split with the bench profile measuring it (173b),
and `UiSettings` is folded into `Settings` (173a).

- **UI scaling** (decisions d155, d159): the options panel does not fit
  every screen — the HUD size slider stops at 115 % for a 1280 × 720
  window, and a phone's 540-point landscape screen overflows it at
  100 % already.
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
  and a render texture's last picture start over.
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
  controls (an engine control component was 0.5.1's non-goal, and 0.6's
  spec kept it out); the UI's pointer is one finger, so two buttons are
  not pressed at once; the courtyard's lobby's text fields cannot be
  typed in on a phone's browser — winit 0.30's web backend raises no
  soft keyboard (`set_ime_allowed` does nothing there), so a phone joins
  by `?join=` and presses the room's buttons; the 2D template's camera
  does not follow and its floor ends; no short hop, buffered jump or
  coyote time. A finger cannot press a world panel (`UiPanel3D`) inside
  a touch zone: the zone takes it (decision 179b), so the courtyard's
  door panel is pressed by touch only in the screen's free top-left
  quarter (decision 186).
- **Conventions** (decision d157): one concept per file, names, the
  dimension suffixes, the error shape and comments that explain why are
  a reviewer's; `print` and `unwrap` are read line by line, not as
  syntax, so a macro that prints or an `unwrap` behind a helper is not
  seen; integration tests over 400 lines are unchecked.
- **Benchmarks** (decisions d150, 173b): the regression check still
  measures the linker as well as the engine; one codegen unit and thin
  LTO took the layout effect out here, and CI's runners are the judge.
- **CI** (decision 164): `fanalor-render`'s and `fanalor-core`'s
  headless GPU tests run in CI before lavapipe is installed and skip
  there (the courtyard's frame tests draw); only the sandbox player's
  wasm has a size budget, and `wasm-opt` is not run; CI's Mesa comes
  from the kisak-mesa PPA until the runner image ships 26.3 or later,
  when the PPA goes and the version check stays. The web test
  `pointerlock.mjs` failed once on WebGPU beside a second Chromium and
  passed alone three times (decision 186): load-dependent. The sandbox's
  wasm is 43 079 bytes under its budget (decision 186).
- **The API** (173b): older event records (`CollisionEvent2D`/`3D`,
  `JointBroken2D`/`3D`, …) stay exhaustive; structs games do not build
  (`Settings`, `RenderSettings`, `SolverParams`, `Limits`, …) have no
  setters; a patch after a minor's break has landed on `main` cannot be
  cut from `main` (RELEASE.md has no branch-off-the-tag steps yet).
- **Clip events** (175): points only, no notify states; one string
  argument; only a sound built in; not replicated; no bridge command.
- **IK** (176): no chains (FABRIK, CCD), no twist or joint limits, no
  foot angle to the ground, no IK in the editor's preview; a foot's
  target jumps to a new step's height in one frame.
- **Ragdolls** (177a, 177b): switching off snaps to the clip (no blend
  back, no get-up), no partial or powered ragdolls, not replicated (each
  end falls its own); Create ragdoll guesses bones (no humanoid map);
  a listening host's own screen shows no fall in the courtyard.
- **Picking** (178): 3D colliders only — no 2D picking, no drawn mesh
  without a collider, no drag events, no bubbling up the hierarchy.
- **World UI** (179a, 179b): no pad navigation into a panel, the IME
  window placed for HUD fields only, a panel in a merged side world not
  drawn, no mipmaps for a far panel.
- **Snapping** (180): a skinned mesh met in its bind pose; no BVH for big
  meshes; no edge or midpoint snaps; no MCP tool for `snap_3d`.
- **Side worlds, variants, context** (181, 182): in context only in the
  3D view; a side world is a copy and does not follow edits made below
  it; a merged world's own lights are not drawn.
- **Thumbnails** (183): a readback waits a frame; a long sound decoded
  on the frame its tile is drawn; stale pictures stay on disk until the
  cache's 64 MB cap; one view per kind.
- **A game of its own** (184): upgrading is the tag edited by hand (or
  the Hub); no Windows or web CI job for a standalone game.
- **Fanalor Hub** (decisions 185, 186): no native folder picker; old
  build folders are never cleaned; no prebuilt engine download; no macOS
  archive. Open starts the editor on an empty scene (above); the Hub is
  an `App` and opens an audio stream and reads an input map, sorting
  layers and render settings it never uses; its crate count is cargo's
  estimate until the build ends.
- **Fanalor Hub, by its first user** (Windows, 2026-12-21, New project
  for the game Feudo), to fix first in 0.6.1:
  - **The folder is typed by hand.** "In folder" wants the usual system
    folder picker (a Browse… button beside the field; `rfd` or the
    platform dialog, behind `fanalor-core` if it needs the window).
  - **"A local engine checkout (engine work)" is not understood.** Say
    what it is for: off, the project takes the engine by the release's
    git tag (what a game wants); on, it builds against an engine folder on
    this machine, for someone changing the engine itself. A line of help
    under it, or the box moved under an "Advanced" fold.
  - **"Project name" refuses `Feudo`** (lowercase, digits and dashes
    only), which the form does not say until Create. Take a title as
    typed ("Feudo") and show the package name made from it (`feudo`),
    as `new-game --title` already does.
- **Seen in 186, older**: the editor logs egui's "widget rect changed
  id between passes" around play, stop and the prefab bar (decision
  162); `cargo xtask guide` leaves the guide's `games/my-game` and
  `games/my-3d-game` behind, as a reader following it would.

## Open questions for the user

- **A finger on a world panel inside a touch zone** (decision 186):
  should a finger that lands on an interactive `UiPanel3D`'s control
  take it from the zone, as 170a lets a HUD control? It reverses 179b's
  pinned test, so it waits for the user's call.

## How a release is built

Carried over from 0.5's spec and kept through 0.5.1's and 0.6's; the
specs are deleted now that their decisions are in `docs/decisions/`. A
patch of fixes with no stages, as 0.5.2 and 0.5.3, has no spec: its pull
requests carry their changelog fragments, and the release assembles
them.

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
  stages 130, 162, 172 and 186 did.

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
