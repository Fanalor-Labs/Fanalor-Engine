# After 0.5.2 — where to pick up

Working file. It holds what is next and what the user still has to
decide; what 0.5.2 fixed is in `changelog/0.x/0.5/0.5.2.md` and the
README's 0.5.2 paragraph, what 0.5.1 built in
`changelog/0.x/0.5/0.5.1.md`, the README's roadmap rows 164–172 and
`docs/decisions/` 164–172. Rewrite it when 0.6 starts; delete it when
nothing here is open.

## 0.5.2: done

A patch with no stages: the fixes after the user's first test
on a real Android phone, merged as #210 (the site's game boxes fit a
phone, a fullscreen button with a landscape lock), #211 (the release
checklist and `cargo xtask release-check`), #212 (the changelog as a
file per release and a fragment per pull request, decision d156) and
#213 (the UI shrinks on a small screen, decision d155; 2D touching
within a distance, decision d091 amended, which fixes breakout's bricks;
footsteps heard on a phone, a quieter fountain; sleepers woken by a
changed collider). The release PR, from `release/0.5.2`, is the version
bump, the changelog, the site, these docs and the wasm sizes; its body
holds the lighter dogfood pass (no decision, as a release with no
stages has none). 0.5.2 breaks APIs in a patch, as 0.5.1 did
(`RenderSettings.ui_scaling`, `SolverParams.touching_distance`,
`Overlaps.near`).

**By hand, the user's:**

- Done: the tag `v0.5.2` on `8c68df5` and the GitHub release, the first
  one not marked pre-release, so `releases/latest` (the site footer's
  link) now resolves.
- **The phone, again** — Android done: on 2026-12-13 the user tried the
  hosted site on the same Android phone as the first test, in Brave,
  after 0.5.2, and everything works. Still open: an iPhone in Safari has
  to be tried at all, on the hosted page — each game's box whole in
  portrait and in landscape, under the header (it shows no Fullscreen
  button, by design); the HUD readable at its shrunk size (about 0.72 on
  a landscape phone, 0.5 in the letterboxed web demos); the courtyard's
  footsteps heard over the fountain; breakout's bricks breaking on every
  hit; decision 171's checklist for the courtyard (walk by the
  bottom-left thumb, look by dragging the right half, tag by the button,
  portrait and a turn mid-touch, no page scroll or zoom, sound from the
  first tap's lift). Not on the hosted page, so not tried on any phone
  yet: the networked courtyard (a `courtyard-server` on the LAN and the
  phone at `?join=ws://HOST:7778` beside a desktop player — its lobby
  room, laid out for a phone since 2026-12-14, pressed by a finger, held
  either way) and the templates' phone controls (decision 170b).

## Next: 0.6

Not specified yet. As before, the spec is written after a look at
Godot, Unity, Unreal and Bevy and shown to the user before any stage
starts. The plan agreed (below) gives its scope; 0.5.1's spec put two
more items there:

- **The courtyard's level as mesh colliders**, with a collision-mesh
  naming convention (`-col`, `UCX_`). Stage 172 tried it: a copy of the
  courtyard with `colliders: Mesh` on `level.glb` and its floor box taken
  out held two players on `courtyard-server` (decision 172), so the
  engine side holds; what is left is the convention and the scene.
- **Removing 0.4's deprecated aliases** (`#[deprecated(since = "0.5.0")]`
  in `fanalor-physics2d`, `fanalor-render` and `fanalor-scene`).

## Carried from 0.5.2

- **UI scaling** (decision d155): the scale cannot be changed from a
  game's tick while it runs (a "HUD size" option in a menu);
  `App::set_ui_scaling` is for start-up.
- **The changelog** (decision d156): the site's changelog pages and the
  GitHub release notes are written by hand from the release's file; a
  fragment's words are checked only by a reviewer; a backport (a 0.5.3
  after 0.6.0) is refused by `changelog release` and written by hand.

## Carried from 0.5.1's Not yets

Each is in its decision's **Not yet**; these are the ones a user is
likely to meet.

- **A lost device** (decision 165): the device is not recreated (the
  game stops drawing until a reload); the poll that first meets a
  driver's own loss can still panic inside wgpu; a lost WebGL2 context
  (`webglcontextlost`) is not handled; the editor's MCP bridge goes
  silent after a loss, since it is polled from the UI frame.
- **Models** (decision 166): loading off the frame thread; a server
  still copies a model's embedded images and charges them to
  `Limits::image_bytes`, so a heavily textured model can be refused on a
  server for images it never draws; a refused `install_images` waits for
  the file to change.
- **The editor's game view** (decision 167): a finger is still read in
  the window's pixels; paused or on the scene view `Input::screen` is the
  window's size; a game's saves go to the editor's folder. Started with
  `--game` and no scene, the editor opens an empty 2D scene, even for a
  3D game (decision 172).
- **Names** (decision 169): `new-game` does not refuse Rust keywords and
  the built-in library's names (`fn`, `std`, `core`, `test`); a client
  calls a listen server's own player "the server", seen again in stage
  172's logs; a peer's name is a number, not its lobby name.
- **Touch** (decisions 170a, 170b, 171): no on-screen drawing of touch
  controls (an engine control component was 0.5.1's non-goal); the UI
  pointer follows the first finger wherever it went down, so a finger on
  a stick can press a button under it; the courtyard's lobby's text
  fields cannot be typed in on a phone's browser — winit 0.30's web
  backend raises no soft keyboard (`set_ime_allowed` does nothing
  there), so a phone joins by `?join=` and presses the room's buttons
  (decision 171, 2026-12-14); the 2D
  template's camera does not follow and its floor ends; no short hop,
  buffered jump or coyote time.
- **CI** (decision 164): `fanalor-render`'s and `fanalor-core`'s
  headless GPU tests run in CI before lavapipe is installed and skip
  there (the courtyard's frame tests draw); only the sandbox player's
  wasm has a size budget, and `wasm-opt` is not run; CI's Mesa comes
  from the kisak-mesa PPA until the runner image ships 26.3 or later,
  when the PPA goes and the version check stays.

## Open questions for the user

- **Breaking changes in a patch release.** 0.5.1 and 0.5.2 both changed
  public APIs under a patch number (each **Breaking** entry in their
  changelogs; 0.5.2's are new public fields on `RenderSettings`,
  `SolverParams` and `Overlaps`); before 1.0 semver lets a minor break,
  not a patch. Keep 0.6.x patches API-compatible (new fields behind
  `#[non_exhaustive]` or a constructor, say) and leave breaking changes
  for 0.7, or accept them in patches as 0.5.1 and 0.5.2 did?
- **An on-screen touch control** (a stick and buttons the engine draws):
  0.6, later, or left to games as the platformer does?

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
fixes with no stages, as 0.5.2, has no spec: its pull requests carry
their changelog fragments, and the release assembles them.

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
