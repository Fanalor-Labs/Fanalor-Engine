# After 0.7.0 — where to pick up

Working file: what is done by hand, what is next, what is still open. What
0.7.0 built is in `changelog/0.x/0.7/0.7.0.md`, the README's rows 187–196
and `docs/decisions/` 187–196. Rewrite it at the next release; delete it
when nothing here is open.

## By hand, the user's

**The release** (RELEASE.md §3 and §4):

- The tag `v0.7.0` on the merge commit, then the GitHub release, which the
  Hub's workflow gives its archives.
- After the tag: `cargo xtask new-game my-game --standalone ../my-game`, 2D
  and `--3d`, with no `--engine-path`, builds from it; CI builds a
  standalone game by path only. Until the tag is out, `main` refuses to make
  one (decision 195a).
- **New 0.7 projects are made with 0.7's own Hub.** 0.6.6's and older Hubs
  offer `v0.7.0` too, and write 0.6's template under that tag; nothing here
  can change a Hub already handed out. Opening and upgrading a project with an older Hub
  works, but it lists nothing that is left to do by hand.
- **`support/0.6` ends with 0.7.0** (RELEASE.md, "A patch while the next
  minor is built"): SECURITY.md supports the latest minor only. To patch 0.6
  for longer, say so there first, protect `support/**` in the repository's
  settings as `main` is, and never mark a 0.6.x release as the latest: the
  site's buttons open `releases/latest`. Otherwise delete the branch.
- Delete merged branches: `git branch -r --merged origin/main` lists them.
  About 140 older ones are not ancestors of `main`; each is read first.

**A real GPU**, where nothing of 0.7 has run:

- What 0.7 costs there is not measured: the occlusion added about half to
  the courtyard's frame on a software rasterizer (decision 193), lamps'
  shadows and decals have figures from there alone (190, 191). Measure the
  courtyard at low, medium and high; the defaults of 194 rest on it.
- ANGLE over Direct3D 11, Chrome's WebGL2 on Windows: lamps' shadows and
  decals were not seen on it.
- The editor: a decal's and an emitter's shape and preview, a material's
  layers in the inspector; of 0.6's, Create ragdoll, a model's variant, Open
  in context, thumbnails on a big folder, snapping.
- A driver's own reset (a Windows TDR) under the editor and the player: the
  recovery ran on llvmpipe only (d158).

**A phone** (RELEASE.md §4), an Android one and an iPhone in Safari, which
has not been tried at all:

- The courtyard at low: what it costs and how it looks, the options by the
  HUD's button, another quality picked by a finger.
- The games' boxes whole in portrait and landscape; decision 171's items
  1–8, the networked courtyard and its lobby among them; the TV and the door
  panel by a thumb (178, 179b); a thumb on the stick beside a second finger
  (170a); both templates' touch controls (170b).
- A pad paired to it, and its help line (171's item 9).

**Other systems**, compiled and not run by hand: hot reload in an editor
opened by the Hub on Windows (#244, #246); copy and paste on Windows, macOS,
Safari and Firefox (d166); a game closed by its cross, by Alt+F4 and from the
task bar on Windows, macOS and Wayland (d170); a hidden field's input method
there (d171); the Hub's Browse… on Windows and a Linux desktop.

## Next

**0.8 is big worlds**: a 3D navigation mesh, LOD, occlusion culling and
terrain. Planned, with no spec yet: the spec comes first, agreed with the
user.

## Open questions for the user

- **A finger that scrolls a list.** The options screen's lists (the
  volumes past the eleventh, the keys) move by the wheel, the keys and a pad,
  not by a finger. Doing it changes the public `Pointer` and decision 170a,
  by which a finger on a control presses it.
- **A finger on a world panel inside a touch zone** (186): should it take
  the finger from the zone, as 170a lets a HUD control? It reverses 179b's
  pinned test.

## Not yet, of 0.7

Each is in its decision's **Not yet**. The lit stage reads 14 of the 16
textures WebGL2 gives it: two are free, for everything still to come.

- **Patching the last minor** (187): fragments left behind by a merge are a
  reviewer's to see.
- **Levels** (188): none for a render texture, a UI panel in the world or an
  atlas's frame; no roughness from a normal map's spread, so a bumpy metal far
  away is a little too shiny; no sampler of a texture's own; no compressed
  textures.
- **Layers** (189): a render texture is no layer; every layer takes the
  first one's size.
- **Lamps' shadows** (190): one tile size for every lamp; a shadow comes and
  goes at once as a lamp gains or loses its tiles; no light cookies; a spot
  light's shadow stops 80° from its axis.
- **Decals** (191): no clip track on a colour or an opacity; no roughness or
  normals of their own; no fade by distance; a prefab of a decal alone has no
  thumbnail; a client that joins late is not sent a mark's age.
- **3D particles** (192b): on the CPU; no mesh particles, trails, collision
  or emitters born of particles; lit ones take the sun and the ambient, not a
  lamp or a shadow; two emitters that share a place are drawn one after the
  other; on a body physics moves, a trail has gaps on a screen faster than
  the ticks; a prefab of an emitter alone has no thumbnail.
- **Occlusion** (193): the scene's opaque meshes are drawn twice; normal maps
  do not turn it.
- **Quality** (194): cascades, counts of lights, the view's distance and its
  scale are not a level's; the level is the platform's, not measured; one
  row, not one a setting.
- **New projects** (195a): between a version's bump and its tag, a build of
  `main` is refused its own tag; the template's digest says that it changed,
  not whether the change breaks.

## Not yet, older

In the decisions of each, and worth knowing before the area is touched: a
lost device (165, d158); a model's loading on the frame's thread and its
images on a server (166); the editor's game view and its empty first scene
(167, 172, 186); touch controls with nothing drawn and no keyboard on a
phone's browser (170a, 170b, 171); clip events (175), IK (176), ragdolls
(177a, 177b), picking (178), world UI (179a, 179b), snapping (180), side
worlds (181, 182), thumbnails (183); standalone games and the Hub (184, 185:
no macOS archive, old build folders kept); prefab instances (d086), hot
reload (d109), a replicated level's instances (d137), prediction (d139),
streamed regions (d151); a palette a skin where pieces could share one (155,
issue #250); 2D queries with no tree of bounds (d165); no encrypted transport
(d167); closing a window that a game cannot refuse (d170). Why an optimised
arm64 APK dies on an emulator that translates it was never reproduced (d173).

In no decision:

- `fanalor-net`: a flush may send 64 packets (`max_packets_per_flush`) while
  an ack covers 33, so sustained bursts can answer `ChannelFull`.
- Benchmarks: `ui/panels-20` takes ~445 µs or ~800 µs by process on one
  binary, the cause not found; `batch/upload-fresh`'s threshold is tight on
  lavapipe.
- A test that a loaded machine can fail: the netplay round trip's bound.
- The render settings' line, and a warning about their file, is logged four
  times as a 3D game starts (196).
- CI: `fanalor-render`'s and `fanalor-core`'s GPU tests skip where they run
  before lavapipe is installed (164); only the sandbox's wasm has a size
  budget, and a build with another Rust than CI's 1.101 reads otherwise
  (d174, `docs/WEB.md`).
- The editor logs egui's "widget rect changed id between passes" around play
  and stop (162).

## How a release is built

A minor has a spec in `docs/superpowers/specs/`: goal, non-goals, the rules
every stage follows, the stages with their acceptance points, and which wait
for which. It is deleted once the release ships and its decisions are in
`docs/decisions/`. A patch has none: its pull requests carry their fragments.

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
- **Execution**: independent stages run in parallel, at most 3 at a time,
  each in its own worktree, branch and `CARGO_TARGET_DIR`; the spec's "Execution" says which wait for which.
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
  stages 162, 186 and 196 did.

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
