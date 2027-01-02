<p align="center">
  <img src="website/assets/logo.png" alt="Fanalor" width="168">
</p>

# Fanalor Engine

[![CI](https://github.com/Fanalor-Labs/Fanalor-Engine/actions/workflows/ci.yml/badge.svg)](https://github.com/Fanalor-Labs/Fanalor-Engine/actions/workflows/ci.yml)

A 2D/3D game engine written in Rust on top of [`wgpu`](https://github.com/gfx-rs/wgpu) (Vulkan, Metal, DX12, GL, WebGPU) and [`winit`](https://github.com/rust-windowing/winit).

> **Status: 0.7.0 — visual quality for 3D.** It has an editor, a player,
> native and web export, multiplayer over UDP and WebSocket, and games
> written as Rust crates the editor hot reloads. 0.5 added 3D as a
> parallel subsystem in the same engine and the same `World`: its own
> transform, cameras and depth-tested pass with PBR materials, lights,
> cascaded shadows and image-based light; its own physics with characters
> and joints; glTF models with their animations and skins; the editor's 3D
> view; mouse look, 3D sound and 3D networking; 2D sprites, scenes and
> HUDs in the 3D world; `cargo xtask new-game --3d` and the networked 3D
> sample `courtyard`. 0.6 made a character react and the world answer:
> events on clips, IK, ragdolls, clicks on 3D objects, UI panels in the 3D
> world, an editor that snaps to surfaces, floors and vertices, and a game
> in a repository of its own with Fanalor Hub; its patches added copy and
> paste, hidden text fields, a screen's and a text's size, a transport of
> the game's own and games on Android phones. 0.7 is how 3D looks: a
> ground that does not shimmer far away and blends up to eight painted
> layers in one material; shadows from point and spot lights; decals —
> footprints, scorches, the ring of an area; 3D particles — fire, smoke,
> dust and sparks; ambient occlusion in corners and contacts; and low,
> medium or high for the player to pick, a phone starting at low. It draws
> on WebGPU and WebGL2. Its cost on a real GPU is not measured yet. From
> 0.7.0 on, a 0.7.x patch keeps the API. See
> [CHANGELOG.md](CHANGELOG.md), which lists each release's notes; 0.7.0's
> has "Migrating from 0.6".

The project site is [fanalor.dev/Fanalor-Engine](https://fanalor.dev/Fanalor-Engine/) (`website/`). English is the default. Spanish (Spain) is at [fanalor.dev/Fanalor-Engine/es/](https://fanalor.dev/Fanalor-Engine/es/).

**New here? Start with [the guide](docs/guide/README.md)** — from install
to a game in a browser. `games/` holds five sample games: `platformer`,
`breakout`, `dodge`, the networked `arena` and the 3D `courtyard`.

## Design stance

- **No engine framework dependencies.** No ECS crate, no scene-graph crate. Core
  systems are written in-house so the architecture stays ours. Well-understood
  leaf libraries (math, serialization, physics, UI widgets) are fair game — but
  the wgpu backend that draws egui is ours, because the official one is pinned
  to an older wgpu.
- **wgpu, not raw Vulkan.** One backend-agnostic API, five platforms, no
  hand-rolled swapchain code.
- **Workspace-first.** Every subsystem is its own crate with an explicit
  dependency direction. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
- **Prior art beats invention.** Writing the core systems in-house does not mean
  guessing at them. Where Unity, Unreal, Godot or Bevy have already settled a
  question — where the editor camera lives, how input is scoped to a viewport,
  what a scene file holds — that answer is researched first and adopted or
  rejected for a stated reason. The reasons live in [docs/decisions/](docs/decisions/), one file
  per decision, indexed in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Requirements

| Tool | Version |
| --- | --- |
| Rust | 1.97+ (stable) |
| Platform toolchain | MSVC Build Tools on Windows; `cc` + Vulkan drivers on Linux |

Install Rust with [rustup](https://rustup.rs). On Linux, the audio and
gamepad layers also need `libasound2-dev`, `libudev-dev` and `pkg-config`;
nothing else is needed — the rest comes from Cargo.

## Build and run

```sh
cargo run -p fanalor-editor      # launch the editor
cargo run -p fanalor-player -- assets/scenes/sandbox.ron   # run a scene, no editor
cargo run -p fanalor-player -- assets/scenes/lights.ron    # 2D lights and shadows
cargo xtask dist                # package build.ron into dist/<name>/ to hand out
cargo xtask dist --manifest platformer.build.ron   # a game with its own code
cargo xtask new-game my-game                      # start a game of your own: games/my-game
cargo xtask new-game my-3d-game --3d              # the same from 3D defaults: a character, a camera, a sun
cargo xtask dist --web          # the same build for the browser (docs/WEB.md)
cargo xtask guide               # run the guide's checked commands, as CI does
cargo xtask pack-atlas <folder>                   # its PNGs into one sheet + .atlas.ron (--trim, --out)
cargo xtask bench               # time the hot paths, bench profile (--compare FILE: check for regressions)
cargo xtask release-check       # a release's mechanical checklist, pass/FAIL per file:line (docs/RELEASE.md)
cargo run -p breakout           # a sample game (also: dodge, platformer)
cargo run -p arena                                # the networked sample: its lobby — host, find on LAN, join
cargo run -p arena -- --host                      # ... or skip it: host a match (UDP 7777, WS 7778)
cargo run -p arena -- --join udp://127.0.0.1:7777 # ... and join it from another terminal
cargo run -p arena --bin arena-server -- --asset-root games/arena/assets  # its dedicated server
cargo run -p courtyard                            # the 3D sample: third person, click for mouse look
cargo run -p courtyard -- --lobby                 # ... networked: its lobby (or --host, --join ADDR)
cargo run -p courtyard --bin courtyard-server -- --asset-root games/courtyard/assets  # its server
cargo run -p fanalor-server -- scenes/sandbox.ron  # serve any scene headless to clients (--help)
cargo run -p fanalor-mcp -- --project .             # MCP server for an AI client (docs/MCP.md)
cargo run -p fanalor-editor -- --bridge             # editor an MCP client can drive live
cargo build --workspace         # build everything
cargo test --workspace          # run tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

The editor opens with a hierarchy on the left, an inspector on the right and the
scene in the middle. `Scene ▸ Spawn sprite` adds an entity; selecting one in the
hierarchy lets the inspector edit its transform and colour. An entity can also
be selected by clicking it in the viewport; clicking empty space clears the
selection. Ctrl-click adds or removes one, Shift-click in the hierarchy takes
the rows between, and a left drag on empty ground draws a box that selects
what it encloses; the gizmo, on the last one picked, moves, turns and scales
them all about it, the inspector edits what they share — a field that differs
shows `—`, and an edit writes that field alone to every one of them — and
`Delete` (the button or the key) removes them all; each is one undo entry. `Ctrl+D` duplicates the selection in place, and `Ctrl+C` / `Ctrl+X` /
`Ctrl+V` copy, cut and paste it — through the system clipboard, so a copy
pastes into another scene or editor window; each copy is numbered apart from
its siblings, `Coin (1)`, `Coin (2)`, as in Unity.

`Scene ▸ New`, `Open…`, `Save` and `Save As…` (`Ctrl+N`, `Ctrl+O`, `Ctrl+S`,
`Ctrl+Shift+S`) work on any scene under the asset root; double-clicking a
scene in the asset browser opens it, and `fanalor-editor scenes/level.ron`
starts with one open. The window title names the scene, with a `*` while it
has unsaved changes — undoing back to the last save clears it — and New,
Open and closing the window ask "save changes?" first.

`Window ▸ Profiler` shows what each frame costs: a graph of frame times
against the 60 and 30 fps lines, and a tree of the engine's scopes (update,
tick, physics and its steps, draw, ui, present) with calls, average, worst
and own milliseconds, each render pass's time on the GPU (where the
adapter can time it), then counters such as entities and contacts. Press
Play to profile the game rather than the editor at rest.

A prefab dropped from the asset browser stays linked to its file: editing the
file (on disk or with the inspector's **Apply to prefab** on an edited instance)
updates every instance, except for the components an instance has changed — the
inspector lists those as overrides, each with a **Revert**. A prefab inside
another stays linked to its own file, and a **variant** (the asset browser's
"Create variant") is a prefab that is another one with overrides: an edit to the
base reaches the variant and its instances but for what each overrides.

The hierarchy lists the scene as a tree. An entity's `Name` is what a row says —
the inspector renames it, and an unnamed one falls back to its index. Dragging a
row onto another makes it that entity's child; dragging it onto the empty space
below the tree makes it a root again. A child's transform is **relative to its
parent**, so moving, turning or scaling a parent carries its children with it,
and `Delete` on a parent deletes everything under it. A reparent keeps the
entity where it is on screen, and is one undo entry.

The inspector edits what a collider touches: a `sensor` checkbox and a toggle
per collision layer, on the row it is on and on the rows it looks at. Sensors
are drawn in their own colour in the debug overlay, since a trigger volume is
otherwise an invisible rectangle.

Physics and parenting do not mix yet: an entity carrying a `RigidBody2D` or a
`Collider2D` cannot be parented, because the solver reads its transform as a
world-space value. The refusal is logged rather than silent.

The bottom panel is the asset browser: everything under the asset root, one
tile per entry, a path bar to walk into a directory and `..` to leave it. A PNG
shows its own pixels; a file this engine has no loader for is listed but dimmed.
Dragging a texture onto the scene adds a sprite where it was dropped, named after
the file and sized to the texture's aspect ratio; dragging it onto the
inspector's `Texture` field assigns it to the selected sprite. Both are one undo
entry. An `.atlas.ron` — a sheet's slicing — shows its first frame as its
tile and drops in as a sprite on frame 0 with the sheet it names already
assigned. The inspector picks the frame, mirrors it on either axis, sizes it
from a pixels-per-unit, and adds an animation: a list of frames and a rate that
plays while the scene is playing. The listing re-reads itself once a second,
so a file saved from an image editor shows up without a refresh.

The left of the toolbar holds the transform tools, and the gizmo drawn over the
selection says what a drag will do before it is started. The gizmos work in
world space, so a child's handles sit where the child is drawn.

| Tool | Key | Gizmo | Drag |
| --- | --- | --- | --- |
| Move | `W` | Two arms on the world axes | An arm moves along it, the centre square moves freely |
| Rotate | `E` | A ring | Anywhere on the ring turns the entity about its own origin |
| Scale | `R` | Two arms on the entity's own axes, square-tipped | An arm grows that local axis, the centre square grows both |

A scale is a ratio of distances from the origin, so dragging a handle to twice
its distance doubles the entity whatever size it already was, and dragging it
through the origin mirrors. A rotate keeps a running total, so a drag that
carries past half a turn keeps turning instead of snapping back. Each drag is
one undo entry, whatever it passes through on the way.

The middle of the toolbar is the transport. The editor starts in edit mode
and simulates nothing until Play is pressed; the viewport is tinted while it is
not editing, so the mode is never in doubt.

| Button | Action |
| --- | --- |
| ▶ / ⏸ | Play, or pause without leaving play |
| ⏭ | Run exactly one fixed physics step (while paused) |
| ⏹ | Stop: put the scene back as it was when play began |

Stop discards every change made while playing — it is a restore, not an undo.
While editing, `Ctrl+Z` / `Ctrl+Y` undo and redo scene edits. `Scene ▸ New`,
`Open`, `Clear` and `Save` stop play first, so none of them acts on a
mid-flight scene.

Camera controls. These belong to the editor, not the engine, and a game built
on `fanalor-core` moves its own camera. Scroll and the keys act only while the
pointer is over the scene; a middle-drag pan, once started, keeps going even
after the pointer leaves it. `WASD` pans only with the right mouse button held,
as it does in Unity and Unreal, because the bare keys belong to the tools.

| Input | Action |
| --- | --- |
| Middle-drag | Pan |
| Scroll wheel | Zoom about the cursor |
| Right-hold + `W` `A` `S` `D` | Pan |
| `F` | Reset the camera |

The player is what a shipped game is: a scene, a window, and no editor in the
binary at all. It takes the scene as its one argument (or, with none, runs the
scene the `build.ron` beside it names), simulates from the first frame, and draws through the `Camera2D` the scene authored — with no active
camera it keeps the default framing and says so in the log.

```sh
fanalor-player [--manifest FILE] [--asset-root DIR] [--title TEXT] [--size WxH] [SCENE]
```

A game is written against the loop with two hooks. `with_update` runs once per
frame and is where input belongs — an edge is only seen once there.
`with_fixed_update` runs before each physics step, with `delta` always the fixed
step, and is where velocities and forces belong. Both are handed a `Tick`: the
world, the input, the delta that applies, the last step's contacts, and the
collision events neither hook has been given yet.

```rust
App::new(config)
    .with_simulation()
    .with_update(|tick| { /* input, cameras, anything per frame */ })
    .with_fixed_update(|tick| { /* velocities, forces, events, per step */ })
    .run();
```

What a collider touches is two bitmasks, `CollisionLayers { layers, mask }`: a
pair interacts only when each side is on a layer the other looks at, so there
is no way for one of them to detect the other and be walked through in return.
A collider marked `Sensor` is detected and never solved — it reports what
enters it and stops nothing, which is what a coin, a checkpoint or a damage
zone is. Both are absent by default, meaning "every layer, and solid".

A `Joint2D` holds two bodies together, or one to the world: a revolute hinge
(with an optional angle limit, motor and return spring), a distance joint (a
rod, a spring, or a rope that goes slack), a weld, a wheel on a sprung
suspension with a motor, a prismatic slider (limits, motor, spring), or a mouse
joint pulling a body to a target. Any of them breaks past its `break_force` or
`break_torque`, and `Tick::broken_joints` says so once. `Physics ▸ Join
selection` hinges the last picked body to the other selected one or to the
world, and the inspector edits the rest; the collider overlay draws every joint,
its axis and its limits. In play, dragging a body pulls it with a mouse joint.

`Tick::events` is the stream of what began and ended touching, sensors
included. Each hook is handed every event exactly once, so a pickup can be
taken in the fixed tick without arriving twice on a fast frame. `Tick::contacts`
stays the state — what the solver resolved this step — and never holds sensors.

The world also answers questions without being touched:

```rust
let hit = query2d::ray(tick.world, foot, Vec2::NEG_Y, 0.7, QueryFilter::new().excluding(player));
let inside = query2d::overlap_aabb(tick.world, min, max, QueryFilter::new());
```

A ray reports the nearest hit — its point, its normal and its distance — and a
ray that starts inside a shape hits it at distance zero rather than reporting
thin air. Queries skip sensors unless asked for them.

```sh
cargo run -p platformer                   # A/D to walk, Space to jump
# The same game in the editor: built together, then loaded and played there.
cargo build -p fanalor-editor -p platformer
cargo run -p fanalor-editor -- --game platformer.build.ron scenes/platformer.ron
# Edit games/platformer/src while it plays: it is rebuilt and swapped in.
```

Useful environment variables (read by `wgpu`):

```sh
WGPU_BACKEND=vulkan|dx12|gl     # force a backend
RUST_LOG=fanalor_render=debug    # per-crate log filtering
```

## Layout

```
Fanalor-Engine/
├── Cargo.toml            # virtual manifest: workspace + shared dep versions
├── CLAUDE.md             # instructions for AI agents working in this repo
├── CONTRIBUTING.md       # setup, checks, branches, commits, pull requests
├── CHANGELOG.md          # the changelog's index: a line per release, its file and tag
├── changelog/            # each release's notes (0.x/0.5/0.5.1.md); unreleased/: a fragment per PR
├── build.ron             # the build `cargo xtask dist` packages
├── assets/               # runtime assets (shaders, textures, scenes)
├── crates/
│   ├── fanalor-ecs/       # entities and components — zero dependencies
│   ├── fanalor-jobs/      # worker pool, scoped jobs that borrow — std only
│   ├── fanalor-profile/   # where a frame's time goes: scopes, counters — std only
│   ├── fanalor-gltf/      # glTF 2.0 bytes into model data  (owns gltf, bevy_mikktspace)
│   ├── fanalor-assets/    # handles, paths, the texture cache, models, hot reload
│   ├── fanalor-render/    # GPU layer: passes, render targets, egui backend  (owns wgpu)
│   ├── fanalor-audio/     # mixer, buses and effects, streaming, the device  (owns cpal, symphonia)
│   ├── fanalor-scene/     # components of both dimensions and the geometry they become
│   ├── fanalor-physics2d/ # 2D rigid bodies, contacts, characters, joints, queries
│   ├── fanalor-physics3d/ # 3D bodies, compounds, characters, joints  (owns parry3d)
│   ├── fanalor-nav/       # navigation grids baked from colliders, A* paths
│   ├── fanalor-net/       # datagram transports (UDP, WebSocket) and connections
│   ├── fanalor-replication/ # snapshots and deltas to clients, interpolation, prediction
│   ├── fanalor-bridge/    # commands to a running editor over a loopback socket
│   ├── fanalor-mcp/       # binary: the MCP server, a project's tools for an AI
│   ├── fanalor-core/      # platform layer: event loop, window  (owns winit)
│   ├── fanalor-editor/    # the editor and its panels: a library, and the binary that calls it
│   ├── fanalor-player/    # binary: runs a scene, or the build beside it
│   ├── fanalor-server/    # binary: a scene headless at a fixed tick, hosted for clients
│   ├── fanalor-build/     # a game's tasks (dist, pack, pack-atlas, migrate) and new-game
│   ├── fanalor-hub/       # binary: Fanalor Hub, the project manager, on each release
│   ├── fanalor-bench/     # benchmarks of the hot paths and the regression check
│   ├── fanalor-testkit/   # headless GPU scaffolding for the integration tests
│   └── xtask/            # `cargo xtask …`: fanalor-build's tasks, bench, guide, conventions, changelog, release-check
├── website/              # the project site (fanalor.dev/Fanalor-Engine), English and Spanish
├── games/
│   ├── platformer/       # sample game crate: the editor loads it, its binary ships it
│   ├── breakout/, dodge/ # two more: physics events; timers, tweens, sensors
│   ├── arena/            # networked sample: a listen or dedicated server, native and web
│   └── courtyard/        # 3D sample: third person, crates, a hinged door, a tower, networked, native and web
└── docs/
    ├── ARCHITECTURE.md   # layering, crate graph, planned crates, the index
    ├── decisions/        # one design decision per file; 3d-overview.md
    ├── api-notes/        # one file per library: verified API quirks
    ├── CONVENTIONS.md    # naming, file/folder rules, code style, benchmarks
    ├── MCP.md            # the MCP server and the live editor bridge
    ├── WEB.md            # building for and testing in the browser
    ├── RELEASE.md        # how a version ships: the checklist issue, each step, release-check
    └── guide/            # the user guide, from install to a shipped game
```

The workspace root is a *virtual manifest* — it has no `src/`, so no crate is
privileged and plain `cargo build` covers everything.

## Roadmap

Version 0.3 closed the 2D base and added networking (stages 88–118);
version 0.4 closed the 2D and networking gaps a game author hits first
(stages 119–131). Stage 131a, a pass on Windows with a real GPU, came
after the 0.4.0 tag; its fixes shipped in 0.5.0.

**Version 0.5 is 3D** (stages 132–163): a parallel subsystem beside 2D in
the same engine — its own transform, camera, physics and depth-tested
pass; the ECS, assets, scenes, editor, audio, input, networking and UI
shared — with glTF models, PBR materials, shadows, a 3D editor view,
2.5D bridges, `cargo xtask new-game --3d` and a networked 3D sample. The
design is "3D: a parallel subsystem" in
[docs/decisions/3d-overview.md](docs/decisions/3d-overview.md), each
stage's detail in its decision.

**Version 0.5.1 pays 0.5's debt** (stages 164–172), with no new
subsystem: CI's software GPU trusted, a lost GPU device that stops the
drawing and says so, a model's mesh colliders on a headless server, the
editor's game view as the game's screen, touch zones and a finger's drag
so both templates and `courtyard` play by touch (since tried on an
Android phone in `courtyard`, not yet in the templates or on an
iPhone), and `cargo xtask new-game` refusing a name the workspace
already uses.

**Version 0.5.2 fixes what a phone found** (no stages): the fixes made
after the engine's first test on a real Android phone, merged as pull
requests #210–#213. The site's game boxes fit a phone, with a fullscreen
button that holds it in landscape; the UI shrinks on a small screen
(decision d155); a 2D solid pair a hair apart touches, so breakout's
bricks break when hit; the courtyard's footsteps are heard on a phone
over a quieter fountain; a sleeping 2D body wakes when its collider
changes. These fixes were tried on the same Android phone after the
release and work; an iPhone is not yet tried. It also adds the
release checklist with `cargo xtask release-check`, and the changelog
as a file per release with a fragment per pull request.

**Version 0.5.3 brings a lost GPU back** (no stages): fixes and small
additions merged as pull requests #216–#221, every change to the
engine's API an addition. A lost GPU device is made again and the game
draws on (decision d158); a game sets its HUD's size from its tick, and
the options screen has a HUD size slider (d159); a finger on a touch
zone never presses or hovers the UI (170a); the courtyard's lobby is
laid out for a phone and its help line names a pad (171); `cargo xtask
new-game` refuses Rust's keywords and built-in crates (169); and `cargo
xtask conventions` checks `docs/CONVENTIONS.md`'s mechanical rules on
every pull request (d157), which renamed the sample platformer's package
`platformer`. The lobby on a phone and the finger fix are not yet tried
on a real phone.

**Version 0.6.0 is animation and interaction** (stages 173–186): the
0.4 names removed and the HUD size folded into `Settings` (173a); the
public API reviewed so that a 0.6.x patch keeps it, checked in CI (173b);
a model's collision meshes by their names (174); events on clips (175);
two-bone IK and a look-at in 3D, with `Game::late_update` (176); ragdolls
simulated (177a) and made from a skin in the editor (177b); clicks on 3D
surfaces (178); UI panels in the 3D world, drawn (179a) and pressed
(179b); 3D snapping to what is drawn (180); a world drawn on its own
(181); a model's variant and, through that world, a prefab edited in
its scene (182); every asset's thumbnail, drawn through it too (183); a game
in a repository of its own (184) and Fanalor Hub, the project manager
(185); then everything played together (186). Scene files are version 3
(`cargo xtask migrate`), and the release's notes have "Migrating from
0.5".

**Version 0.6.1 fixes what a first game found** (no stages): fixes
merged as pull requests #247–#249 and #251, the engine's API kept
(decision 173b), from what the first game made by Fanalor Hub in its own
repository met on Windows. Hot reload rebuilds only the game's and the
editor's libraries, so Windows no longer refuses it while the editor
runs, and the editor never unloads a game's library while it runs, so
Play after a reload no longer crashes it (decisions d109, d108); a
capsule character walking along a box floor's diagonal stays on it; the
Hub's "New project" takes a game's title as written, has a Browse…
button for every folder and explains the engine checkout under Advanced
(185); and a new game's CI no longer runs out of disk. Hot reload on
Windows is not yet tried on a real Windows machine.

**Version 0.6.2 is fixes and small additions** (no stages): merged as
pull requests #254, #255 and #263–#266, the engine's API kept (decision
173b) and only added to. A game quits
from its tick with `tick.quit()`, for a Quit button in full screen; in
the editor it stops Play and on a dedicated server it stops the run
(d162). The options screen writes every word in the game's language,
English where a table has none, and has a Language row kept in
`Settings` (d161). A sound too far to be heard gives its mixer voice
back and plays on from where it would be when it comes back into range,
and a full mixer takes the music last, so 64 far loops no longer
silence it (d163). A custom surface material can move its vertices, for
trees, grass and banners in the wind, in its picture, shadow and
picking (d164). Skinned meshes find their joints once, not every frame
(a hundred six-piece characters prepare in a quarter of the time), and
a game's opening scene brings its prefab instances in step with their
prefabs, as every other way of opening a scene does.

**Version 0.6.3 is what online games asked for** (no stages): issues
#268–#271, the engine's API kept (decision 173b) and only added to. A
text field copies, cuts and pastes by the system's keys, in a browser
too; `tick.clipboard` reads and writes the clipboard from a tick, and
`UiSecretCopy` marks a field whose text is a key to copy (d166).
`tick.measure_text` answers how large a text is drawn at a width and how
many lines it takes, by the layout that draws it, for a chat's lines or
a tag as wide as its name (d168). `NetConfig::with_wrapper` puts a game's
own transport, one that encrypts for example, around the sockets the
engine opens, on a dedicated server and its command line too, and
`Transport::max_payload` says how many bytes it carries (d167). A 3D
character's move and the 3D queries look only at the colliders near
them, with the same answers: a move among 800 far boxes goes from 49 µs
to 1.7 (d165). Copy and paste are not yet tried by hand on Windows or
macOS, nor in Safari or Firefox.

**Version 0.6.4 is what a game asked for** (no stages): fixes and small
additions, the engine's API kept (decision 173b) and only added to. A
predicted entity is no longer drawn in the past on a frame with no fixed
step in it, as any screen over 60 Hz has: what a snapshot says of it
waits for the step that replays the inputs since (d139). A 3D mesh
collider is solid in a world with no 3D body, from the first tick, for a
character's move and every query (d172). A scene change brings in step
with their files only the prefab instances the new scene brings, so a
`Persistent` HUD keeps its texts and its hidden panels (d086), and a
replication client's level brings its own instances whole (d137).
`UiHiddenText` marks a text field that shows a sign for each letter, for
a password (d171). `tick.close_requested()` is true in one last frame as
the window closes, where a game saves (d170). `tick.ui.screen()` is the
screen in the points a HUD is laid out in (d168). A surface material may
name eight textures of its own, in a browser too, for a ground that
blends several (d169). Closing the window is not yet tried by hand on
Windows, macOS or Wayland.

**Version 0.6.5 runs a game on Android** (no stages): one thing a game
asked for, the engine's API kept (decision 173b) and only added to.
`fanalor_core::android_main!(start)` in a game's library makes it an app
the system opens, and `cargo xtask dist --android` packages it as an APK
for 64-bit phones with Android 9 or newer, with no Java, Gradle or Android
Studio (d173, `docs/ANDROID.md`). It has the whole screen, plays by touch,
saves in the app's own folder and goes on from where it was when its player
comes back from another app. The courtyard was tried by hand on a real
phone, and on an emulated one with OpenGL ES.

**Version 0.6.6 answers three requests from a game** (no stages), the API
kept and only added to. A server's lag compensation in 3D costs by the
characters it marks, not by everything that stands in the world (decision
156). An on-screen button hears a tap while a text field is typed in (170a).
`cargo xtask dist --android-emulator` packages a game for the Android
emulator on a PC (d173).

**Version 0.7.0 is visual quality for 3D** (stages 187–196): 0.6 patched
on its own branch while 0.7 is built (187); a picture's smaller levels for
the surfaces that show it, and anisotropic filtering (188); a material's
texture that holds layers, and a ground shader that blends eight (189);
shadows from point and spot lights (190); decals on 3D surfaces (191); what
the particles of both dimensions share (192a) and the 3D emitter (192b);
ambient occlusion and soft particles (193); the graphics' quality, picked by
the player (194); the courtyard with all of it (195) and new projects made
for the engines that read them (195a); then everything played together
(196). Scene files are version 4 (`cargo xtask migrate`), and the release's
notes have "Migrating from 0.6". Bloom, the tone curves and automatic
exposure are 0.5's or older. 0.7 was built and tested on software
rasterizers: what it costs on a real GPU is still to be measured.

**What comes next** is planned, not built; each release gets a spec of its
own, after a look at Godot, Unity, Unreal and Bevy. **0.8** is big worlds: a
3D navigation mesh, LOD, occlusion culling and terrain.

| Stage | Scope | State |
| --- | --- | --- |
| 1 | Window + wgpu surface + clear pass | done |
| 2 | Shaders, render pipeline, first triangle | done |
| 3 | Vertex/index buffers | done |
| 4 | Uniforms, bind groups, 2D camera | done |
| 5 | Textures and samplers | done |
| 6 | In-house ECS | done |
| 7 | Transforms, sprites, batched rendering from the world | done |
| 8 | Editor UI: hierarchy, inspector, viewport | done |
| 9 | Scene serialization | done |
| 10 | Picking: click to select, stable draw order | done |
| 11a | Translate gizmo, and a line pipeline to draw it | done |
| 11b-1 | Rigid bodies, fixed-step integration, contact detection | done |
| 11b-2 | The contact solver: bodies stop overlapping and stack | done |
| 11b-3 | Rotation, oriented boxes, two-point manifolds | done |
| 12a | Asset store: handles, paths, cache | done |
| 12b | Textures per sprite, batched by texture | done |
| 12c | Hot reload: watch, debounce, swap under a stable handle | done |
| 13 | Play mode: snapshot on Play, restore on Stop | done |
| 14 | Undo and redo: per-entity records, one entry per interaction | done |
| 15 | Rotate and scale gizmos, `W`/`E`/`R` tools | done |
| 16 | Names, parent/child transforms, the hierarchy as a tree | done |
| 17 | Asset browser: a dock of the asset root, drag to place | done |
| 18 | The game camera: a scene component, and a game view | done |
| 19 | The player: a second binary that runs a scene with no editor | done |
| 20 | The game's turn: a per-frame tick, a fixed tick, and input | done |
| 21 | Gameplay physics: layers, sensors, collision events, queries | done |
| 22 | Sprite sheets: atlases, regions, flips, frame animation | done |
| 23 | Audio: mixer, buses, sources, hot reload, audition | done |
| 24 | Prefabs: spawn from a tick, author in the editor | done |
| 25 | Tilemaps: layers, generated colliders, paint tool | done |
| 26 | Text and screen-space UI: fonts, glyph atlas, `UiRect` HUD | done |
| 27a | Input actions: map file, action edges, rebinding | done |
| 27b | Gamepads: pad bindings, analog dead zones | done |
| 28 | Sweep-and-prune broad phase, sleeping islands | done |
| 29 | Export: `build.ron` manifest and `cargo xtask dist` | done |
| 30 | Scene changes and additive loading from a tick, `Persistent` | done |
| 31 | Save games: typed slots in a per-user folder | done |
| 32 | Parallax layers, drawn and picked through the camera | done |
| 33 | Camera culling: per quad, per tilemap chunk | done |
| 34 | Vertex alpha, particle emitters | done |
| 35 | UI buttons: pointer, focus navigation, `tick.ui` | done |
| 36 | `dist` for games with their own binary; shared logging | done |
| 37 | Repeating parallax backgrounds | done |
| 38 | Animated tiles | done |
| 39 | Auto-tiling: 16-frame terrains, painted from the editor | done |
| 40 | Auto-tiling: the 47-tile blob with corners | done |
| 41 | Sorting layers: named bands above `sort_order` | done |
| 42 | Sorting layers from `default.layers.ron`; project files hot reload | done |
| 43 | Post-processing: a graded pass between the world and the HUD | done |
| 44 | Tilemap chunk mesh cache; the frame batch keeps its buffers | done |
| 45 | GPU particles: compute-stepped rings, drawn in painter's order | done |
| 46 | Job system (`fanalor-jobs`); batch sort keyed once | done |
| 47 | Render graph for the post chain; bloom | done |
| 48 | Dense `WorldTransforms`; the parallel batch pre-pass measured and removed | done |
| 49 | Scene textures decoded across the job pool | done |
| 50 | GPU particle emitters culled by a conservative bound | done |
| 51 | Particle collisions against the scene's colliders, CPU and GPU | done |
| 52 | 2D lights: point lights and an ambient, a light map in the render graph | done |
| 53 | 2D shadows: casters from colliders or polygons, a polar shadow map per light | done |
| 54 | A lit sample scene, drawn by a test that checks its shadows | done |
| 55 | Shadow caster polygons edited in the viewport | done |
| 56 | Spot lights: a cone on a point light, aimed by its entity | done |
| 57 | Normal maps on sprites, shaded by lights with a height | done |
| 58 | Light layers: a light lights only what shares one of its bits | done |
| 59 | Shadows from a sprite's silhouette, traced from its alpha | done |
| 60a | Spot lights culled, drawn and shadowed by their cone's reach | done |
| 60b | Normal maps on tilemap layers, laid out as the sheet | done |
| 60c | Light layers on text and particle emitters, GPU ones included | done |
| 61a | Shadow casters block only the lights of their light layers | done |
| 61b | Global lights: the ambient lifted for the pixels of their layers | done |
| 62 | Light cookies: an image over a light that tints and shapes it | done |
| 63a | Multi-selection: Ctrl/Shift clicks, box select, outlines, Delete | done |
| 63b | The gizmo moves, turns and scales the whole selection | done |
| 63c | Duplicate, copy and paste, through the system clipboard as text | done |
| 64 | Prefab instances follow their file: overrides, Apply, Revert | done |
| 65 | Joints: revolute (limit, motor), distance (rod, spring, rope), weld | done |
| 66a | Property animation: `.anim.ron` clips of eased keys, `AnimationPlayer` | done |
| 66b | Timeline: tracks, keys on a time strip, eases, preview pose, Save/Revert | done |
| 67 | Shape casts; `CharacterBody2D` and `move_and_slide`: slopes, steps, snap | done |
| 68 | One-way platforms for bodies and characters; characters ride moving floors | done |
| 69 | Camera rig: follow (smoothing, dead zone, look-ahead, bounds) and trauma shake | done |
| 70 | Animation state machines: `.animator.ron` parameters, states, transitions | done |
| 71 | Navigation (`fanalor-nav`): grids baked from colliders, A* paths, a top-down chaser | done |
| M1 | Engine prep for an MCP server: components by name with templates, headless sessions, screenshots, captured logs | done |
| M2 | `fanalor-mcp`: scenes, assets, headless runs with screenshots, build and test — over stdio | done |
| M3 | The live editor bridge: an AI edits, plays and screenshots a running editor, each edit one undo entry | done |
| 72 | Scenes in the editor: New, Open, Save As, unsaved-changes prompt, title, CLI scene | done |
| 73 | Profiler (`fanalor-profile`): frame scopes and counters, the editor's Profiler window, MCP profiles | done |
| 74 | GPU time per render pass in the profiler, read back without waiting | done |
| W1 | The engine builds for `wasm32`; every asset read through one funnel | done |
| W2 | A scene runs in a browser: the asset pack, WebGPU with a WebGL2 fallback | done |
| W3 | Sound and input in the browser; games with their own code on the web | done |
| W4 | `cargo xtask dist --web`: a folder any static server hosts | done |
| 75a | Capsule and convex polygon colliders, in every query, a fit to the sprite | done |
| 75b | Continuous collision: fast bodies stop at walls, bullets at bodies too | done |
| 76 | The game as a plugin: the editor loads a game crate's library and Play runs it | done |
| 77 | Hot reload: an edit to the game's code is rebuilt and swapped in mid-play | done |
| 78 | `cargo xtask new-game`: a game crate to play, edit in the editor and package | done |
| 79 | UI images: 9-slice panels, image buttons, rows and columns | done |
| 80 | UI controls: slider, toggle, text field with IME, scrolling lists | done |
| 81 | Text wrapping and localization: string tables per language | done |
| 82 | Tweens and timers from the tick, gone with their entity | done |
| 83 | Sprite materials: a WGSL fragment and its uniforms, on every backend | done |
| 84 | Several cameras: split screen, render textures, pixel-perfect views | done |
| 85 | Editor comfort: grid snapping, a console, project settings | done |
| 86 | Touch: fingers as pointers, a tap as a click, virtual sticks | done |
| 87 | Version 0.1: a user guide checked by CI, two more sample games, every public item documented | done |
| 88 | Rebound controls saved through the saves storage, the web included | done |
| 89 | Window settings from a tick: fullscreen, size, vsync, monitor modes | done |
| 90 | An options-screen prefab: display, audio, rebinding | done |
| 91 | Shaped text: HarfBuzz runs, a fallback font chain per language | done |
| 92 | Bidirectional text and Unicode line breaking; the caret in visual order | done |
| 93 | Rich text: inline colour, bold, size, font and icons | done |
| 94 | UI 3: dropdown, tooltip, tabs, swappable themes | done |
| 95 | Texture packer: `cargo xtask pack-atlas`, trimmed regions, pivots | done |
| 96 | Atlas editor: slice by grid or by hand, preview, undo | done |
| 97 | Tilemap editor: palette, stamps, rotation, flood fill, eyedropper | done |
| 98 | Tiles with their own collision shapes and custom data | done |
| 99 | Particles 2: curves, gradients, emitter shapes, spin, flipbooks — CPU and GPU | done |
| 100 | Particle editor: curve and gradient widgets, live preview, presets | done |
| 101 | `Line2D`, `Polygon2D` and `Trail2D` in the sprite batch | done |
| 102 | 2D bones: skeletons, cut-out animation, two-bone IK | done |
| 103 | Skinned sprite meshes: weights painted, deformed on the GPU | done |
| 104 | Streaming music, loop points, equal-power crossfades | done |
| 105 | Bus effects: filters, delay, reverb, ducking; `default.buses.ron` | done |
| 106 | Editor: prefab edit mode, search in hierarchy and assets | done |
| 107 | Benchmarks (`fanalor-bench`, `cargo xtask bench`) and a regression check in CI | done |
| 108 | Performance: instanced sprite quads, kept upload buffers, linear scene parsing | done |
| 109 | Big worlds: regions streamed around anchors, loading screens | done |
| 110 | Version 0.3: guide chapters for 88–118, the changelog (0.2 and 0.3 ship together) | done |
| 111 | `fanalor-net`: UDP and WebSocket transports, the web included | done |
| 112 | Connections, channels and typed messages | done |
| 113 | `fanalor-server`; host, join, listen servers | done |
| 114 | Replication: replicated components, snapshots, deltas, budgets | done |
| 115 | Interpolation of remote entities through a jitter buffer | done |
| 116 | Prediction and reconciliation of the local player | done |
| 117 | Network play in the editor: clients, link conditions, counters | done |
| 118 | `games/arena`: a networked sample, native and web | done |
| 119 | Animator crossfades; exit time counting loops | done |
| 120 | Blend trees: 1D and 2D directional, synced children | done |
| 121 | Animator layers (masks, override, additive); timeline record mode, key copy, clip undo | done |
| 122 | Joints: wheel, prismatic, mouse; revolute spring; breaking | done |
| 123 | Characters push bodies, keep speed on slopes, turn with their floor | done |
| 124 | The camera turns: rotated views, rotational shake, group framing | done |
| 125 | Editing many entities at once; numbered duplicates | done |
| 126 | Prefab variants; nested prefabs follow their file | done |
| 127 | Interest management: relevance by distance on a grid, with hysteresis | done |
| 128 | Lag compensation: rewound hit queries within a bound | done |
| 129 | A lobby and LAN discovery; a lobby screen in new games | done |
| 130 | Dogfood pass: the 0.4 stages played together | done |
| 131 | Version 0.4: guide chapters for 119–129, the changelog | done |
| 131a | Hardware pass: Windows and a real GPU, and what they found | done |
| 132 | Paired names (`Transform2D`, `Camera2D`, …), scene format version 2, `cargo xtask migrate` | done |
| 133 | `Transform3D`, the hierarchy in both dimensions, `Placement` for prefab roots | done |
| 134 | 3D values in keyframes, interpolation and prediction; interest over (x, z) with a 3D distance, `InterestPoint` | done |
| 135 | The 3D depth pass: reversed Z, `Camera3D`, `MeshInstance3D`, built-in meshes, frustum culling, instanced unlit drawing | done |
| 136 | One frame, both worlds: 2D and 3D cameras by priority, overlays, HDR with MSAA and tone curves (AgX), 3D into render textures | done |
| 137 | Standard surface materials: glTF metallic-roughness lit by Filament's BRDF, alpha mask and blend, unlit; one `DirectionalLight3D`, `Environment3D` ambient; the inspector's live preview | done |
| 138 | Custom surface materials: a WGSL `surface()` starting from the standard, its uniforms and four named textures, lit or unlit; checked with naga, a broken one drawn as its standard block with its error; `.wgsl` hot reload; the inspector's custom fields and recompiling preview | done |
| 139 | Lights and the environment: `PointLight3D`, `SpotLight3D`, up to four suns, light layers; forward with each mesh's eight most important lights; a gradient sky, ambient energy, height fog | done |
| 140 | Directional shadows, cascaded: one sun a view, 1–4 cascades in a `Depth32Float` array, practical splits, sphere-fitted and texel-snapped, casters flattened in the vertex stage, comparison PCF with slope and normal bias; `cast_shadows`/`receive_shadows`, cut-out shadows, the project's shadow resolution | done |
| 141 | Image-based light from an HDR sky: an equirectangular `.hdr` panorama drawn as the sky and, with `ambient: FromSky`, lighting by nine SH coefficients and a GGX-prefiltered cube with a split-sum table (fragment passes, no compute); hot reload, the daylight gradient standing in for a missing one; the project's cube size | done |
| 142 | Physical light units and exposure: `light_units: Simple \| Physical` in `default.render.ron` — one stored `energy`, shown as lux, lumens and candela, nits through K = 1.2·2¹⁵; `Camera3D::exposure` by EV100, manual or adapted on the GPU (a centre-weighted log-average by fragment passes, two 1×1 targets, no readback); the editor's switch, unit fields and EV100 readout | done |
| 143 | glTF I: `fanalor-gltf` parses `.gltf`/`.glb` from bytes (checked accessors, caps, URIs confined to the root, refusals with reasons, MikkTSpace tangents); `Models` stores a model's primitives, surface materials and PNG/JPEG images under sub-asset paths (`crate.glb#Mesh0/Primitive0`), loaded on demand, hot reloaded under stable handles, native and web | done |
| 144 | glTF II: a model is a prefab its file generates — nodes as entities (`Transform3D`, `MeshInstance3D` per primitive, lights, inactive cameras), record ids from node paths, instance ids derived from the root; instances follow re-imports keeping overrides, lost ones reported; `x.glb.import.ron` (scale, material overrides by name, colliders stored for 149) re-syncs every instance; the browser's model thumbnail and Instantiate; models unloaded across scene changes | done |
| 145 | The editor's 3D view I: a 2D/3D switch remembered per scene, `ViewportCamera3D` (fly, orbit, pan, dolly, F, numpad views, axis widget, orthographic), a fading ground grid, a preview sun and sky never saved, the cascade debug view; `view_camera_3d` over the bridge | done |
| 146 | The editor's 3D view II: picking through a GPU ID pass (`Rgba32Uint` id and depth, read back a frame later), icons for lights, cameras and sounds, a box that selects by world bounds in its sub-frustum, a prefab or mesh file dropped onto the surface under the pointer, the selection outlined | done |
| 147 | The editor's 3D view III: one gizmo for move (arms, planes, screen centre), rotate (rings, view ring, trackball) and scale (arms, uniform), a constant screen size, end-on fading, Local/Global and Pivot/Centre, snapping with Ctrl's flip, group drags as one undo; frustum, light, cone, sun and audio overlays; a selected camera's picture in an inset; a 3D `drag` and `camera_inset` over the bridge | done |
| 148 | 3D physics I: `fanalor-physics3d` over `parry3d` geometry — `RigidBody3D`, `Collider3D` (sphere, box, capsule, cylinder, hull, mesh), SAP broad phase, feature-keyed warm starting, TGS Soft with two-tangent friction and restitution, stepped after 2D in the fixed tick; the stack and pile gate; `fanalor-physics` renamed `fanalor-physics2d` | done |
| 149 | 3D physics II: a `Collider3D` under a body joins its compound (mass and inertia summed), one under no body is static where the hierarchy puts it; sleeping islands (`can_sleep`); shared `CollisionLayers` and `Sensor`; `CollisionEvent3D` once per begin and end through `Tick::events_3d`; a model's `colliders: Convex \| Mesh` makes them; the inspector, collider wireframes in the 3D view, play mode restoring 3D bodies | done |
| 150 | Fixed-step pose interpolation, both dimensions: `physics_interpolation` in `default.render.ron` (off by default) draws bodies, characters and `InterpolatedPose` entities between their last two ticks — a draw-time override, the transform keeping the tick; `reset_interpolation` for teleports; children, cameras on bodies and `CameraFollow2D` follow the drawn pose | done |
| 151 | Mouse look: raw `DeviceEvent::MouseMotion` in `Input::mouse_motion` apart from the cursor's delta, `Binding::MouseMotion { axis, direction, scale }` read as a rate in a stick's unit beside the right stick, rebound and saved like any control; `tick.window.set_cursor_grab` (`Locked`, `Confined`; X11 confines) and `set_cursor_visible` carried out between frames, let go of on focus loss and held again on focus; web pointer lock after a gesture with the page's release read back; the editor's game view holds the cursor on a click, Escape gives it back | done |
| 152 | 3D physics III: `query3d::{ray, shape_cast, overlap}` with one `QueryFilter` shared with 2D; continuous collision for fast bodies (speculative contacts widened by their travel, swept against static colliders after the solve); `CharacterBody3D` cast and slid by `move_and_slide` — steps, snap, slopes at constant speed, pushing crates, carried by a moving floor's pose, owning its model's colliders; `CameraFollow3D` third person on a spring arm (`SpringArm`) or first person, turned by look actions read per frame; camera rigs of both dimensions aim at this frame's drawn pose; `Tick::physics_3d` and `gravity_3d` | done |
| 153 | 3D physics IV: `Joint3D` — fixed, hinge (limit, motor, spring), ball (cone, twist), prismatic (limit, motor, spring), distance (min/max, a spring softening them) and mouse — solved soft in every sub-step beside the contacts, a hinge's or ball's limit held with its anchors; breaking removes it and raises `JointBroken3D` once (`Tick::broken_joints_3d`; `JointBroken` is `JointBroken2D`); joined bodies don't collide unless asked; joints link sleeping islands; the editor's Joint 3D inspector per kind, gizmos for anchors, axes and limits, and a play-mode mouse-joint drag in the 3D view | done |
| 154 | 3D animation: `Light3DColor`/`Energy`/`Range` and `MeshColor` clip properties; record mode keys a 3D gizmo drag, rotation keys edited as Euler kept as typed and stored as quaternions; the animator's trees, layers and crossfades over 3D; a glTF model's animations as clips (`#Animation0`, `#Animation/Walk`) over its entities by path — `STEP`/`LINEAR` key for key, `CUBICSPLINE` cut into linear keys within 10⁻⁴ —, read-only, looping from the import settings, hot reloaded, unread channels said once | done |
| 155 | Skeletal skinning: joints are entities, `Skin3D` naming them by path from an ancestor so each prefab copy binds its own; a second vertex stream (`Uint16x4` joints, `Unorm16x4` weights normalised exactly) and a 256-joint palette of 3×4 matrices at a dynamic offset, so WebGL2 runs it; skinned meshes drawn alone, culled by their posed joints, in the shadow, ID and outline passes; glTF skins imported; 154's clips move the joints; a missing joint held with the mesh, said once, 257 refused; the selected skin's bones in the 3D view; the `skinning3d` bench | done |
| 156 | 3D networking: `replicate_as::<T, Wire>()` per-type wire forms; `Transform3D` as `Transform3DWire` — translation 3×f32, rotation smallest-three in 6 bytes (canonical, ≤ 1.5·10⁻⁴ rad), scale one f32 when uniform: 23 bytes where postcard took 40 (wire version 6); `PoseHistory3D` over `LagCompensated` `Collider3D`s, compounds included, and `Rewound3D` rays, shape casts and overlaps at the client's view time (`Net::rewound_3d`), held to `max_rewind`; a predicted character's contact re-derived before the replay, both dimensions (`refresh_contact`); the editor's Network window maps and counts 3D entities; `replication3d` bench | done |
| 157 | 2.5D: `Sprite3D` — texture or atlas frame, `pixel_size`, billboards `Full`/`YAxis`, alpha mask or blend, shaded or unlit — instanced through a generated surface material, depth-sorted when blended, casting a cut-out shadow and picked by its pixels, animated as `Sprite2D`; a `.rendertexture.ron` as a surface's image, so a `Camera2D` shows a 2D scene on a mesh, drawn before the 3D camera showing it, and a camera leaves out what shows its own texture; `UiFollow` keeps a `UiRect` over a projected entity; `Camera3D::world_to_viewport`/`viewport_to_ray` public | done |
| 158 | 3D audio: `AudioSource`/`AudioListener` shared — a source on a `Transform3D` is heard by the 3D listener through `fanalor_audio::spatial3d`, 2D's falloff over the 3D distance and an equal-power pan from its direction in the listener's frame (right +X, forward −Z), behind panned by its side; a 2D source ignores a 3D listener and the reverse, a source with no listener of its dimension plays unpositioned, one with no transform is 2D at the origin as a listener with none is; the 3D view's listener icon and facing | done |
| 159 | `cargo xtask new-game --3d`: the same crate from 3D defaults — a `CharacterBody3D` player with a capsule model walked where its `CameraFollow3D` camera looks (the `AudioListener` on the camera), a static floor, a shadowed `DirectionalLight3D`, an `Environment3D` sky and `RigidBody3D` crates; the right stick turning the camera at any time, the mouse only once a click holds the cursor; `physics_interpolation` on and `editor.ron` in the 3D view; nothing records the dimension, and the 2D template is unchanged (pinned by digest) | done |
| 160 | `games/courtyard`, the 3D sample: a third-person `CharacterBody3D` pushing crates and swinging a hinged `Joint3D` door, sensor gems, a skinned character's idle/walk/run `Blend1D` tree, a `Sprite3D` NPC with a `UiFollow` tag, a top-down `Camera3D` minimap and a TV's 2D game through render textures, footsteps by `TickAudio::play_at` (a one-shot at an entity's place, 2D and 3D) and a fountain, shadows, an HDR sky, mouse look; every asset generated in-house (CC0) and checked; a plugin test, a first-frame reference, a web test; `courtyard_frame` benchmark with `Headless` GPU timing | done |
| 161 | `games/courtyard` networked: the lobby screen, LAN discovery, join by address, a listen server and the `courtyard-server` dedicated server, web clients over WebSocket; the server owns the crates, the door and the gems, a client predicts only its own `CharacterBody3D` (`Pass`: a replay pushes nothing) and interpolates the rest; a lag-compensated tag ray over 3D colliders at the shooter's view time that stuns; interest in space, a tower whose top floor is out of it from the yard by height; `dist` packages a game's server; tested by a headless server and two clients over a 60 ms, jittered, 5 % lossy link | done |
| 162 | Dogfood pass: courtyard solo, hosted and on its dedicated server, platformer, arena and the `character` example played headless; the editor's 0.5 script played live on a 3D project under Xvfb (open, navigate, place a glTF model, move it, play, grab and release the cursor, stop, undo; a prefab cut around a model and instanced back), its bridge part — place, move, play, stop, undo, the prefab round trip — replayed by `tests/place3d.rs` in CI; fixed: a client's prefab children, the courtyard's door out of interest, the character example's collider, a playing game's clicks in the editor's game view, a prefab nesting a model instance, model drag-and-drop, the bridge's `instantiate`/`prefab_create`; 0.4.0 scenes open and draw as they did; wasm sizes and benches measured | done |
| 163 | Version 0.5: guide chapters for 132–161, the changelog with "Migrating from 0.4", the 3D overview and crate tables as built | done |
| 164 | CI's software GPU, trusted: `read_rgba8` returns a `Result` (`ScreenshotError::Readback`), never a black picture; a failed GPU test prints its adapter and the engine's captured log and leaves its shots as PNGs CI uploads (`logging::init_captured`, `fanalor_testkit::Evidence`, the courtyard's witness); crash backtraces fetch Mesa's debug symbols for the installed build; the web player's wasm held to a size budget (`cargo xtask web-size`); a soak workflow counting the courtyard frame tests' failures — lavapipe's corrupted frames 7/90 by default, 1/90 single-threaded — and CI's courtyard frame step run with `LP_NUM_THREADS=1` as a mitigation (dropped with Mesa 26.3, #203) | done |
| 165 | A lost device stops the drawing: `GpuContext` records the loss (`is_lost`, `loss`, said once through `take_unsaid_loss`) and after it counts uncaptured errors, never a panic; `upload_buffer` (unmapped `create_buffer` + `Queue::write_buffer`) replaces every `create_buffer_init`, which `clippy.toml` disallows; every poll goes through `GpuContext::poll`, which skips a lost device; the redraw and `Headless::screenshot` skip the GPU once lost (`ScreenshotError::DeviceLost`) while the game ticks on, paced at 60 a second natively, the loss logged once and, on WebGPU, the page's status line "the GPU stopped; reload the page"; a guarded close goes at once and the editor writes unsaved changes to a recovery file | done |
| 166 | Mesh colliders on a headless server: a model's images are an optional sink of its load, so a world with no renderer loads the models its mesh colliders name — triangles and materials, not images, and not the models only drawn — and a renderer arriving later uploads the images without touching a mesh revision (`Models::install_images`, `Headless::meshes`/`models`) | done |
| 167 | The editor's game view is the game's screen: while it plays, the area it shows (`UiFrame::give_game_screen`) is `Input::screen` and the cursor is read in its target's pixels — though egui holds the pointer, and `CURSOR_OUTSIDE` off the view — and the HUD's controls run there, so the platformer's Save and Fullscreen answer in editor play; a button no update faced draws its `Normal` face, so an authored HUD shows its rest colours while editing; the bridge's `game_view` shows the view and says where it is | done |
| 168 | Editor leftovers: one Create ▸ 3D table (`Item3D`, 12 items, each a `Transform3D` and no `Transform2D`) read by the hierarchy's Create menu and the Scene menu's new Spawn 3D; the hierarchy's rows keyed by their place in the walk, so spawn, despawn and reparent raise 0 of egui's "changed id between passes" warnings (3 of 5 such changes did) | done |
| 169 | Names: `cargo xtask new-game` refuses, writing nothing, a name the workspace uses — a member package, library or binary from `cargo metadata`, a package in `Cargo.lock`, or a dependency the template's `Cargo.toml` gives every game (`fanalor-platformer`, `xtask`, `courtyard-server`, `log`, `glam`) — and the names cargo forbids a binary (`deps`) and Windows a folder (`con`), compared as cargo folds `-` and `_`, naming every user; `Net::who(peer)` names a peer as the session sees it — alone "the player", a listen server "the host" (until a frame after its player leaves), a dedicated server and to a client "the server", a client "peer n" on every end — and the courtyard and the arena log through it | done |
| 170a | Touch input: every zone a rectangle in whole percent and `TouchZone::Area` any part of the screen, refused off it when a map loads; a finger belongs to the smallest bound zone it went down in for its life, so a jump button inside the look half does not also look; `Binding::TouchDrag`, a finger's drag as a share of the screen's shorter side per second — 10.0 for 100 px in a 1/60 s frame on 1200 × 600 at scale 1, alike at 60 and 144 Hz; a resize is not a drag, a cancel lifts where it was; the engine's stick walks up and down, so the platformer's ladders climb on a phone; every shipped map reads as before | done |
| 170b | The templates on a phone, and a jump: the 2D template a side-view `CharacterBody2D` with a box on a floor, walking, falling by `tick.gravity` and jumping off the floor (its pin re-digested on purpose, guide chapter 3 following); the 3D one looking by a finger dragged on the right half and jumping by a button inside it, `Player::jump_speed` 4.5 m/s — a jump 1.07 m high, landing within 1 cm, none in the air; a press asked in `update`, done in the next step; arena's stick moves up and down | done |
| 171 | Courtyard on a phone: its map walks by the bottom-left stick — run held from the same dead zone, so the push is the speed, a full one a run (4.15 m in 60 frames; a walk-only stick tops out at 1.87 m) — looks by a finger dragged on the right half (23.1° for 10 frames of 10 px) and tags by a button inside it that does not look (0.0000°); the HUD's controls line names the touch screen from the first finger and the keys again from the next key or pad button, never a click; a client's thumb walks its player 3.39 m on the server; a web test walks it into a gem and tags once by Chromium's own touch events; the web player asks for sound on every key, click and touch end until the page's `AudioContext` runs, so a touch-only player hears it (a touch's down does not activate a page) | done |
| 172 | Dogfood pass and version 0.5.1: the workspace suite on lavapipe with none skipped, the editor's ten bridge suites, every sample scene in the player, each sample game alone, the arena and the courtyard hosted and on their dedicated servers with bots, the editor driven live on the courtyard and on both generated games, `new-game`'s refusals, the courtyard's and the platformer's web tests (touch, a lost device), the guide, the benchmarks and the migration check; the courtyard's level as mesh colliders held two players on `courtyard-server` with its floor box removed; fixed: the bones sample's knees, whose tracks named the shins without their thighs; wasm sizes measured (+0.2–0.4 % since 162); the changelog, STATUS.md rewritten, the spec deleted | done |
| 173a | The 0.4 names go: the 22 deprecated aliases of 0.5 (scene, physics2d, render, core) and their 14 `#[allow(deprecated)]` removed, scene files of 0.4 still loading; the HUD size folded into `Settings::ui_scale`, options file version 2 — 0.5's pair of files (both `localStorage` keys on the web) read as one, `ui.settings.ron` removed only after a save succeeded, a failed one leaving both byte for byte; the platformer's 1.15 kept across a restart, natively and in the browser | done |
| 173b | A patch keeps the API: 46 error enums, 4 error structs, 26 settings, params, config and options structs and 4 records a game reads (`Overlaps`, 175's fired events) `#[non_exhaustive]`, each pinned by a `compile_fail` doctest (80, every one checked to compile without its mark); `with_…` setters and constructors (`WindowConfig::new`, `PlayParams::new`, `Advertise::new`) for what games build, every game, template, test and guide literal moved; a CI job running `cargo semver-checks --release-type patch` on each pull request against its base, and a patch release against its minor's newest tag; the 2D names whose twin exists suffixed (`JointKind2D`, `ContactPoint2D`, `Touching2D`, `Shot2D`, `Lighting2D`, `query2d`, …); `cargo xtask bench` with one codegen unit and thin LTO; physics2d's `continuous.rs` split, move only | done |
| 174 | A model's collision meshes by name: Godot's `-col`, `-convcol`, `-colonly`, `-convcolonly` (any case, after `-`, `_` or `$`, Blender's `.001` kept) and Unreal's `UCX_`, `UBX_`, `USP_`, `UCP_` (any case, at the start, as UE5's Interchange) make a node's triangles, hull, or a box, sphere or capsule fitted to its `POSITION` accessors' declared bounds (`PrimitiveOutline::bounds`); collision-only nodes never drawn, names stripped unless a sibling holds the name, ids kept, clips and joints finding the renamed entities; a mesh with its own `UCX_` meshes takes no `colliders:` shape; a lying `UCP_`, a flat `UBX_` and unpaired prefixes said once; `ModelImport::collision_names` (default true) and the inspector's "N colliders from names"; the courtyard's level collides by `-col` ground, 23 `UBX_` boxes and a `UCX_Fountain_01` hull, with 0 level colliders placed by its scene — two bots on `courtyard-server` for 10 s in CI, none below y = −1 | done |
| 175 | Events on clips: `ClipEvent` (a name, a string argument, an optional sound at a target, a minimum weight) on `AnimationClip::events` and, for a model's clips, `ModelImport::events`; fired once a crossing at any frame rate — 20 in 10 s of a 1 s loop with two at 1/60, 1/144 and 1/30 s — forward, across a wrap, over several loops in one advance, backwards in reverse, never on a seek (nor the move after it), a pause or a scrub; at most 1000 events' worth of whole loops an advance; weighed by the crossfade at the event's own moment (0.500 at the middle of a 0.2 s fade, at 60 and 144 Hz), the blend tree's share and the layer, a threshold above it to fire, and only the heaviest clip with events of a blend tree firing (a walk/run at 0.3/0.7: Run's footfalls alone; a walk at 0.2 under an idle still steps); handed to the next frame's `Tick::clip_events`, each once, and its sound played by core at its target; the Timeline's events lane, undone a gesture at a time, a model's clip's file written again; the courtyard's footsteps from its clips' events at each foot's mid-stance (20 walking and 33 running in 10 s, against 19 and 32 by the stride arithmetic they replace; 12 at 0.5 m/s; every gap 23–25 frames at 3.5 ± 0.1 m/s; none in a fall); `keyframes/events-4` against `events-0` | done |
| 176 | IK in 3D: `TwoBoneIk3D` on a limb's tip (a pole, `align_tip`, a weight) and `LookAt3D` on a joint (a forward, a limit), targets by path from an ancestor; solved after the clips, the steps, the pose blend and the new `Game::late_update`, before the camera rigs, through the drawn poses and only while simulating, put back before the next frame's clips; a 0.45/0.42 m limb reaches 1000 seeded targets within 1e-4 m, its knee in the pole's plane within 1e-3 rad, straight at 0.87 m out of reach, halfway at weight 0.5 and the clip's bit for bit at 0, exact under a root scaled 2× or mirrored; a look stops at 60° ± 0.1° of a 90° target; a hand on a falling ball within 1e-4 m in the frame it is drawn there; a limb that cannot solve says why once in 600 frames and moves nothing; `TwoBoneIk` renamed `TwoBoneIk2D`, scene format version 3, every shipped file migrated; the inspector's sections and the 3D view's chain, target and pole; a knee bent about its own hinge, a pole turning the hip (hinge kept within 3.5e-4 rad); a look keeps its up; game library ABI 2; the courtyard's feet within 0.008 m of a 34° flight, its hips lowered 0.125 m (≤ 0.35), the clip's pose on the flat (0 m), never stood on a pushed crate or a wall, the hips held 0.30 m down along a 0.3 m kerb (bob 1e-7 m); heads eased to a player within 4 m; `ik3d/100-limbs` (0.20 ms) | done |
| 177a | Ragdolls I, the simulation: `Ragdoll3D` on a model's root (bones by joint path, each a shape placed in its joint, a mass, a ball, hinge or fixed link) switched `active` spawns a body per bone at the root, moving as its joint was drawn moving, jointed to its parent's; the joints driven where the bodies are drawn, after the steps and the blend; a part never touches its owner and a character never meets one; left out of saves, the play snapshot, the hierarchy and replication; off, the clips pose the joints again that frame; IK skips a ragdolled joint, the owner's clips say nothing; the courtyard character's 11-bone test ragdoll settles in 3 s (0.029 m/s, −0.003 m, 1.91° past a limit at worst), its joints within 2.5e-7 m of their parts at 1/50 s, its hips starting at 5.000 m/s from a 5 m/s run, the clip's pose exact the frame after, 100 cycles leaving no entity, a predicted player walking through one corrected 0 m, two seeded falls bit-equal; the courtyard's `HandL`/`HandR` tips; `ragdoll3d/20-ragdolls` (1.19 ms) | done |
| 177b | Ragdolls II, made in the editor: Create ragdoll (inspector, bridge `ragdoll_create`) on a `Skin3D` or a model's root reads its skeleton as authored — pelvis and chest boxes, the head's sphere, a capsule down every other bone a quarter of its length across (2–15 cm), no two unlinked bodies overlapping, 45°/30° balls at each joint's authored turn (`rest`), a water mass — as one undo entry; a row per bone in the inspector; the selected ragdoll's bodies and links drawn in the 3D view; the bridge's `component_set` sets a playing world; the courtyard's tagged players fall for their stun on every client (knocked backwards, on `RAGDOLLS` looking at the level and ragdolls; players, crates and the door on `MOVERS`) and never on the server: hips under 0.4 m in 0.35 s, the clip's pose the frame after, the server's capsule and the prediction moved 0.0 m; the editor test's fall changes 9.5 % of the picture | done |
| 178 | Clicks on 3D surfaces: a shared `Pickable` mark on a `Collider3D` or a 3D body, registered with a template and a checkbox in the inspector's 3D collision group (alone on a character); each frame the mouse on the game's screen (its middle while locked) and every finger no touch zone and no HUD control has are sampled before the HUD's controls update and cast `query3d::ray_from_outside` (every solid collider, every layer, 1000 m; `tick.pointer_3d` sets the filter and the reach) through the topmost 3D screen camera under it, past the HUD — its controls, drawn panels and images, an open list or a typed-in field, not text alone; `Tick::pointer_events_3d` gives `Enter`/`Exit`/`Press`/`Release`/`Click` per pointer (`Mouse` or `Finger(id)`) and every button, naming the collider met and its body, with the point, normal and distance — (0, 0, 0.5) within 1e-3 m and +Z within 1e-4 for a box under a camera at (0, 0, 5); a wall in front hides it, a HUD button over it takes the click, a despawned box is exited once, split screen picks through the camera under the pointer, a camera in its own capsule still picks, a cancel or lost focus clicks nothing, a pause keeps the hover, a zone's finger picks nothing, a mark with no collider warns once after 30 frames; the courtyard's TV switched on and off by a click or a tap; `pick3d/1000-colliders` against `pick3d/1000-colliders-no-pointer` | done |
| 179a | A world UI: `UiPanel3D` on a 3D entity lays the `UiRect`s under it out on its own points (`size × pixels_per_metre`; the screen's shrink and HUD scale leave it alone), batches them with the HUD's batch, hashes them with the revisions of the textures they name, and draws them into a texture the engine makes — at most 2048 a side, shrunk in step and said once — only when that moved, before the shots, straight-alpha; shown on a quad through a generated surface as a `Sprite3D` is, picked in the ID pass; a 1 × 0.5 m panel at 400 px/m is 400 × 200 and its red 100 × 50 corner is 100 ± 1 × 50 ± 1 px square on; 10-point margins are 380 × 180 at two window sizes and a HUD scale of 1.5; a still panel drawn once in 60 frames, a text or a button's face once more; 0 pixels from behind one-sided, mirrored two-sided; Create ▸ 3D ▸ UI Panel and its inspector; `scenes/ui_panel3d.ron` on WebGPU and WebGL2; `ui/panels-20` | done |
| 179b | World UI pressed: every pointer the HUD and the zones leave meets the interactive `UiPanel3D`s' planes on its ray nearest first (`UiPanel3D::hit` → `PanelHit`; inside, the drawn face unless double-sided; a bare part lets it on to the panel behind), nearer than the first solid collider (1 cm's grace for a panel flush on a wall), and the point is that panel's pointer; `UiControls` keeps hovered, pressed and tip per root (`update_with_panels`, `PanelInput`, `held_on`), the focus, open list and clicks one; a press on a panel's control keeps the pointer until release; a panel's control or drawn rect gives the world no event, nor does any press while a list is open or a field typed in (`took_press`); a panel's button keeps no focus; `UiPanel3D::interactive`; a 100 × 40 button 2 m ahead hovered in 1 frame, 1 click, ±2 points at its edges in and out square on and turned 60°, a crate in front 0, the HUD over it the HUD's, a slider dragged to 1.0 ± 0.01, a field typed `abc`, 1 exit and 1 enter between two panels, a tap 1, a zone's finger 0, two fingers on two panels 1 each; the courtyard's door panel turns the door past 80° on the server in 0.92 s from a client, under 10° back, and shoved, swings back open; `ui/panels-20-pointed` 0.23 ms | done |
| 180 | 3D snapping to what is drawn: a Ctrl+Shift drag of the move gizmo's centre sets the selection on the mesh under the pointer, its side facing the surface on it — on a wall within 1e-3 m, and with the snap menu's **Align to normal** its up along the normal within 1e-3 rad; End drops each selected top straight down until its box touches a mesh — a 1 m cube from y = 5 onto a plane at 0 ± 1e-4 m, onto a 30° ramp by its lowest corner within 1e-3 m with none below — one undo entry for three, nothing below said in one Console line and nothing moved; V held drags by the selection's vertex nearest the pointer onto another mesh's (corner on corner within 1e-5 m); all through `fanalor_scene::mesh_ray`'s CPU rays and box sweeps against the meshes' triangles (10 000 rays on `builtin:cube`'s faces within 1e-5 m and 1e-5 of the normal; a 64 × 32 UV sphere within its facets' sagitta); an orthographic front or side view's grid stands in its plane (`GridPlane3D`); the bridge's `snap_3d`; `mesh_ray/100k-triangles` | done |
| 181 | A world drawn on its own: a scene or prefab spawned into a side `World`, resolved through the app's stores and never ticked, stepped, heard or replicated; drawn alone framed by its bounds (a 3D shot, or a 2D view fitted to its batch; the courtyard's player fills 18.1 % of 128 px, the coin's middle is its texel) or merged into the editor's 3D view at a tint and a placement, drawn as nothing in its pick and outline (half strength within 4/255; a click on it selects nothing); a broken entity said once per world; dropped, its models let go before the next draw (50 opened and dropped leave 0) | done |
| 182 | 3D prefab editing: **Create variant** on a model's tile and a model instance's root writes `crate Variant.prefab.ron`, whose root is the model's instance — given a `Collider3D` in prefab mode, an instance has exactly one more, a re-export moving a node moves it with the collider kept, Apply from an instance writes the variant and the other follows, the `.glb` byte for byte unchanged; **Open in context** draws the scene set aside around the prefab in a side world at half strength (`[169, 149, 124]` for `[170, 149, 124]`), standing at the inverse of the instance's placement, the view's camera carried with it (within 1e-4); a click on it selects nothing, Save writes the prefab's 2 records alone, a toggle back to isolation, Back leaves the scene, its history and its `*` as they were and the 3D camera within 1e-4; the bridge's `prefab_open_in_context`, `prefab_context`, `prefab_apply`, `prefab_revert` and `view_click_3d` | done |
| 183 | Asset thumbnails: a generator per kind — a scene, prefab or model drawn alone through a side world (seen from +Z), a surface material on a sphere and a sprite material on a sprite, a sky's panorama exposed for its own light and tone-mapped small, a sound's waveform, a font's "Aa" — one a frame, asked only by tiles on screen; kept as 128-px PNGs in `.fanalor/thumbnails/` under a key over the file and every file its walk reads (a nested prefab's model's image), read before anything is drawn, a corrupt one drawn again and said once, 64 MB at most, least recently shown out; 20 prefabs drawn 1 a frame in 20 frames, read back whole in a new session's first frame; an image under a nested prefab redraws exactly 3; a 440 Hz sine at 0.5 peaks 0.5 ± 0.02 in every column; the d158 order pinned; `UiFrame::asset_thumbnail`, `Headless::thumbnails`, the bridge's `thumbnails`; `thumbnails/1000-shown` | done |
| 184 | A game in a repository of its own: `cargo xtask new-game <name> --standalone <dir> [--3d] [--engine-path <engine>]` writes a workspace — `game/`, `<name>-editor` built there from the engine as a library (`fanalor_editor::main`), `<name>-xtask` running the engine's game tasks (`fanalor-build`) on `game/build.ron`, `<name>-mcp` and its `.mcp.json`, a README, CLAUDE.md and CI — taking the engine by its release's git tag (or a path), third-party versions, profiles and `Cargo.lock` the engine's own, nothing written naming the engine's layout; the in-workspace game byte for byte as before; CI generates a 2D and a 3D one by path, each built, tested, linted and migrated clean, the 2D packaged by `dist`, the 3D one's editor playing it under Xvfb (walked over 0.5 m, back within 1e-4 on Stop) and rebuilding and loading a game `cargo build --workspace` left; a plain `cargo build` is the game and its editor; the editor's hot reload builds into its own target folder and refuses a library built elsewhere; `standalone::reseed_lock` for an upgrade; the editor's title names the engine's version | done |
| 185 | Fanalor Hub, the project manager (`fanalor-hub`): a list of standalone projects in the per-user data folder, each with its engine tag (`path` for a checkout), a missing folder red with Remove from list only and never deleted; New project from 184's template (`fanalor_build`'s `standalone::create`) on a chosen tag or an engine checkout; Open builds the editor and the game in one `cargo build --message-format json` shown as *N of M crates* (the closure from `cargo metadata`), errors copyable, a failed build launching nothing, then starts the editor detached on `--game`, having built exactly the set its hot reload builds (the game and each member taking `fanalor-editor` as a normal dependency) in the same folders, so a game edit hot-reloads without the engine compiled again (an end-to-end test under Xvfb); every project on a version compiles in one `build/<V>/` (`build.build-dir`) in the per-user cache folder with its editor in its own `target/`, `owners.ron` recording what each local package's files were when its project built it and cleaning one another build changed — another project's, or an editor's hot reload (measured: one project was handed the other's binary) — under a lock between Hubs; the list saved under a lock by merging, read-only when newer; Add existing refuses a folder that is no project with the reason; Upgrade offers `git ls-remote` tags (offline the Hub's own), refuses an open editor, a running build and uncommitted changes (backs up a project outside git, once confirmed), rewrites every `fanalor-*` tag keeping every other byte, reseeds the engine's `Cargo.lock` of the new tag (the one it carries for its own, the tag's read from the engine's repository with one shallow fetch for another, the project's kept and the risk said when that read fails; never `cargo update`), backs up a `Cargo.lock` git does not track, `cargo xtask migrate`, builds, and says how to roll back; cancel stopping cargo's whole process group; `cargo`/`rustup` found or the platform's rustup instructions; `fanalor_core::saves::dir::data_dir` and `cache_dir`; the Hub's window drawn on lavapipe; a release workflow attaching Windows and Linux archives | done |
| 186 | Dogfood pass: the workspace suite on lavapipe with none skipped, the editor's 14 bridge suites, the platformer's hot reload and the Hub's end-to-end test, every sample scene in the player, each sample game alone, the arena and the courtyard hosted and on their dedicated servers with bots (the level colliding by its names on the server, tagged players falling as ragdolls), the courtyard's TV and door panel clicked natively and in Chromium, the editor's 0.6 script live over its bridge (a ragdoll, floor, surface and vertex snaps, a model variant, a prefab in context, thumbnails) on the courtyard, both generated games and a standalone game, Fanalor Hub making and opening a project, the web tests, the guide, 0.5.3's files migrated and 0.5.3's platformer, arena, courtyard and template games built against 0.6 by the migration notes (one moved to its own repository); fixed: the courtyard's camera turning under a free mouse, the editor greeting a game opened with `--game` alone with the engine's demo, a standalone game's upgrade step naming `v0.7.0`; benchmarks against 0.5.3 (no regression; 8 faster) and wasm sizes measured (+3.4–3.7 % since 0.5.3) | done |
| 187 | The last minor patched while the next is built: `support/0.6`, cut from the newest 0.6 tag before 0.7's first break, takes the fixes and releases, CI runs on it and each job compares with the pull request's own base, `cargo xtask changelog release` takes the next patch of an older minor and keeps the index in order, and each release is merged into `main` by its tag (docs/RELEASE.md) | done |
| 188 | Mipmaps and anisotropic filtering for 3D surfaces: a surface asks for a picture's levels by what it reads — colour averaged in linear light, a normal map made unit again, data as it is, a cut-out's coverage kept — made on the worker that decodes it, one picture a frame in the browser; `RenderSettings::anisotropy`, 4 by default; a far floor no longer shimmers and no 2D picture changes ([decision 188](docs/decisions/188-a-surface-asks-for-a-pictures-levels-by-what-it-reads.md)) | done |
| 189 | A surface material's own textures go from eight back to four, each of which may hold up to 256 pictures in layers, read by number: one of the sixteen a browser's shader has whatever it holds; the layers resized to one size, a missing one the checker alone, one reloaded alone, made off the frame as a scene loads; a material of five to eight refused with what to write; a ground shader of eight layers by painted weights shipped with a new 3D game; layer counts of 1, 2, 5, 6, 7, 8 and 12 read back natively and in Chromium on WebGL2 and WebGPU ([decision 189](docs/decisions/189-a-materials-texture-may-hold-layers.md)) | done |
| 190 | Point and spot lights cast shadows: `shadows` on `PointLight3D` and `SpotLight3D`, none by default; sixteen tiles of one more layer of the sun's map — a spot light takes one, a point light six — for the lights largest on screen, each keeping its own until another is clearly larger; a tile drawn again only when what it shows changed, so two point lights and four spots standing still draw none; no seam on a plain wall; `RenderSettings::lamp_shadow_tiles`, 0 for none ([decision 190](docs/decisions/190-point-and-spot-lights-cast-through-tiles.md)) | done |
| 191 | `Decal3D`: a picture, a disc or a ring laid over the surfaces in a box, before the light — the sun, the shadows and the lamps fall on it, `emission` shows it in the dark, `normal_fade` keeps it off the faces turned away, `layers` and `order` say what takes it and what covers what, a `lifetime` fades it out; custom surfaces take it too; `tick.decal` leaves one, the project's `decal_limit` letting the oldest go; 64 a view from one uniform block and 16 a mesh, named in bits its instance had spare, the pictures in one atlas whose levels never bleed; a ring of 2 m within half a pixel of its circle; no decal, the same picture to the bit; WebGL2 too ([decision 191](docs/decisions/191-a-decal-is-read-in-the-lit-shader-before-the-light.md)) | done |
| 192a | What particles of both dimensions share — births, bursts, sizes and colours over a life, an emitter's seed, and the inspector's curve, gradient and flipbook editors — free of 2D's emitter, which is `ParticleEmitter2D` now that a 3D one comes (192b); scene format version 4, a version 3 scene with an emitter loading and saving as its twin; 18 emitters stepped 400 times, the same to the bit | done |
| 192b | `ParticleEmitter3D`: fire, smoke, dust and sparks between the meshes — born at a point or through a sphere, a box, a cone or a ring, pulled, dragged and turned by 2D's curves, gradients and flipbooks, facing the camera, upright, flat on the ground or drawn out along the motion, by alpha or added, lit by the sun and the ambient or in their own colours; simulated on the CPU and drawn in one instanced draw an emitter of 64 bytes a particle, sorted among the blended by its middle; a wall hides the one behind it and a pane behind one shows round it, added light the same in any order within 1/255, on WebGL2 too; ten emitters of 1 000 advanced and written in 0.42 ms on one core; Create ▸ 3D ▸ Particles, the live preview, the shape drawn in the view | done |
| 193 | Ambient occlusion: the opaque surfaces' depth drawn first, by the same vertex stage as every pass, ground truth occlusion made from it at half the size and read by the lit surfaces into the ambient alone — a corner 30 to 43 % darker than the open wall, which keeps all its light, with no halo round a box before a far wall; one texture more in the lit stage, 14 of WebGL2's 16; off, the same picture to the bit and no pass; `ParticleEmitter3D::soft`, a particle that fades before the floor by the same depth ([decision 193](docs/decisions/193-corners-darken-by-the-depth-drawn-first.md)) | done |
| 194 | The player picks the 3D graphics' quality: low, medium or high, on the options screen and from `tick.graphics`, drawn from the next frame and kept with the other options; the platform's until then — high on a computer, medium in its browser, low on a phone; high is the project's own settings and the lower two each a most, a setting at a time, under `quality` in `default.render.ron`; an options file with a word the game does not know keeps the rest ([decision 194](docs/decisions/194-a-lower-quality-is-the-most-a-level-draws.md)) | done |
| 195 | The courtyard, the 3D sample, with what 0.7 draws, made as a game makes it: a ground of flagstones, moss and worn earth, a torch that flickers and casts shadows with its flame and smoke, footprints that fade and dust at a run's steps, a ring where a tag would land, ambient occlusion, and the options screen by mouse, keys, gamepad and finger; each screen makes its own effects, in a match too ([decision 195](docs/decisions/195-the-courtyard-uses-what-0-7-added-together.md)) | done |
| 195a | A new project is made for the engines that read it: `template/since.txt` names the first engine the template is for, and `new-game --standalone` and Fanalor Hub refuse any but that one and the later patches of its minor before writing anything, saying what to use instead — that version's own Hub or checkout; a checkout is judged by its own files, and a build on its way to a release is refused its tag until it is out; a digest of the template and `release-check` hold the file to the release ([decision 195a](docs/decisions/195a-a-new-project-is-made-for-the-engines-that-read-it.md)) | done |
| 196 | Dogfood pass: all that 0.7 added in one scene, at each quality, as the quality changes in play, over a lost device, scene changes and saved files and in a split screen, kept as a test; an hour of play compressed; 0.6.6's scenes drawn by both versions and its courtyard built on 0.7 unchanged; the workspace suite on lavapipe with none skipped, the editor's 14 bridge suites and the editor live on the courtyard, both generated games and a standalone one, every sample scene and game, the arena and the courtyard hosted and on their servers with bots, the web tests and the guide; no engine bug found, a browser test made to wait for a busy machine; benchmarks against 0.6.6 (no regression; 2D frames the same, 3D ones pay ambient occlusion where it is on) and wasm sizes (+2.0–3.5 % since 0.6.0) ([decision 196](docs/decisions/196-the-0-7-stages-played-together.md)) | done |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md): setup, the checks a change must pass,
the project's hard rules, branches, Conventional Commits and the pull request
flow. Naming and file rules are in [docs/CONVENTIONS.md](docs/CONVENTIONS.md).
Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md);
vulnerabilities are reported as [SECURITY.md](SECURITY.md) says.

## License

MIT — see [LICENSE](LICENSE).
