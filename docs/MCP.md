# The Fanalor MCP server

`fanalor-mcp` lets an AI client — Claude Code, Claude Desktop, any MCP client —
work in a Fanalor project: read and edit scenes, write assets, run a scene
headless and look at a screenshot of it, build and test. It speaks MCP over
stdio and works on the project's files; no editor needs to be open. With an
editor running, its `editor_*` tools drive that editor live.

## Running it

```sh
cargo run -p fanalor-mcp -- --project . [--assets assets] [--editor-port 47810]
```

The asset root is `<project>/assets` unless `--assets` names another;
`--editor-port` is where the `editor_*` tools look for an editor (47810 by
default). The log
goes to stderr; stdout is the protocol's.

To give Claude Code the tools in this repository, add a `.mcp.json` at its
root (build once first — `cargo build -p fanalor-mcp` — so the first start is
not a compile):

```json
{
  "mcpServers": {
    "fanalor": {
      "command": "cargo",
      "args": ["run", "-q", "-p", "fanalor-mcp", "--", "--project", "."]
    }
  }
}
```

## Tools

| Tool | What it does |
| --- | --- |
| `components_list` | Every component a scene entity can carry, whether it names other entities, and its **template** — its default value as RON, the starting point for writing one |
| `assets_list` | A directory of the asset root, with each entry's kind |
| `scenes_list` | Every scene (which is also every prefab) |
| `scene_read` | A scene's entities: id, name, parent, components as RON; the project's `light_units`, and under `Physical` each light's `photometric` value (lux, lumens and candela, nits) |
| `scene_create` | A new, empty scene |
| `entity_spawn` | An entity with components (name → RON), a name, a parent |
| `entity_delete` | An entity and everything under it |
| `entity_reparent` | An entity under another, or a root |
| `entity_rename` | An entity's name |
| `component_set` / `component_remove` | One component, by registered name |
| `prefab_instantiate` | A prefab placed in a scene, linked to its file: at `x`, `y` — and `z` for a 3D prefab or a glTF model, refused without one |
| `prefab_variant` | A new prefab whose root is an instance of a base — a prefab or a glTF model — following it but for its overrides |
| `asset_read` / `asset_write` | A RON asset's text; written only once it reads as what its name says (scene, `.anim.ron`, `.animator.ron`, `.input.ron`, `.atlas.ron`, `.layers.ron`, a model's `.glb.import.ron`) |
| `run_scene` | The scene run headless for some frames, actions held on the frames given; answers where things ended up (or chosen entities in full), the engine's log, a screenshot, and with `profile` where each frame's time went |
| `project_build` / `project_test` / `project_dist` | cargo, with arguments the tool builds; `project_build` of no package, in a game's own repository, builds the game and its editor — not the workspace, whose tools would make a library the editor refuses (stage 184) |

**Entities** are named by id (the UUID `scene_read` gives) or by a path of
names from a root: `"Player"`, `"Player/Arm"`.

**Components** are RON as scene files hold them. Some components take only the
fields that differ from their defaults; others need every field — start from
`components_list`'s template and change what you need. A value that does not
read is refused with the format's own message. Names are the registered ones
`components_list` gives — `Transform2D`, `Sprite2D`, `Collider2D` since 0.5;
a scene written by 0.4 (`Transform`, `Sprite`, …) is read through the
engine's loader, so `scene_read` answers it in the new names, and the next
edit saves it as version 2.

**An entity is 2D or 3D** (0.5): `component_set` (and `editor_component_set`,
`entity_spawn`) refuses a `Transform3D` on an entity that carries a
`Transform2D` or the reverse, and a transform that would put the entity in a
chain of the other dimension; `entity_reparent` refuses a 3D entity under a
2D one and the reverse. Each refusal says why, and the file is untouched.

**Every edit is saved at once, or not at all**: a failed edit leaves the file
byte-identical.

## Driving a running editor

Start the editor with the bridge on:

```sh
cargo run -p fanalor-editor -- --bridge          # port 47810
cargo run -p fanalor-editor -- --bridge 47900    # another port; pass --editor-port to fanalor-mcp
```

The `editor_*` tools then act on what the person has open, and the person
sees each change appear:

| Tool | What it does |
| --- | --- |
| `editor_status` | Scene, unsaved changes, play state, selection, entity count, what undo and redo would do; `game`: the game library loaded (`loaded`) or why none is (`problem`), and whether a build of it runs or is asked for (`building`) — a library the editor refused at start-up is built with it once (stage 184) |
| `editor_read` | The open scene, live: entities with ids, names, parents, components as RON |
| `editor_spawn` / `editor_delete` / `editor_reparent` / `editor_rename` | As the file tools, on the open scene |
| `editor_component_set` / `editor_component_remove` | One component, by registered name |
| `editor_instantiate` | A prefab or a glTF model placed as the asset browser's drop places one, linked to its file: its root at `at` (`[x, y]` for a 2D prefab, `[x, y, z]` metres for a 3D one or a model; where the file put it when left out; in the parent's frame under one), under `parent`; selected |
| `editor_select` | Select entities (the last the primary); an empty list clears |
| `editor_history` | `undo` or `redo` — the person's edits or an AI's |
| `editor_save` | The scene to its file, or to `path` (Save As) |
| `editor_open` / `editor_new` | Another scene, or an empty one; refused over unsaved changes unless `discard_changes` |
| `editor_play` | `play`, `pause`, `step` (with `frames`), `stop` (the authored scene back) |
| `editor_input` | Hold an input action for some frames while playing, through its first binding that can be held (a key, button or stick — not the mouse's motion) |
| `editor_profile` | Where the frames go: frame time and fps, each scope's calls and milliseconds as a tree, GPU milliseconds per render pass, counters; records as long as it needs |
| `editor_view_camera_3d` | Show the 3D view and place its camera: `position`, `target`, `projection` (`perspective` / `orthographic`), each kept when left out; answers where it stands |
| `editor_screenshot` | The viewport as last drawn — scene, lights, grade, or the 3D view after `editor_view_camera_3d` — as an image |

**Every edit is one undo entry**, labelled `AI: spawn`, `AI: set component`
and so on: Ctrl+Z in the editor takes it back like the person's own. Edits
and saves are refused while playing, but for `editor_component_set`, which
then sets the component on the running game — no undo entry, and gone at
Stop with the rest of play (switching a `Ragdoll3D` on to watch it fall,
stage 177b); its answer says `"playing": true`. Reads show the live world.

The file tools and the editor tools are separate on purpose: with an editor
open on a scene, edit it through `editor_*` — a file written underneath it
would be overwritten by the editor's next save. No editor listening is an
answer that says how to start one.

## The bridge on its own

The `editor_*` tools are a front for the editor bridge, which a script or
a test can speak directly: one JSON object a line over TCP on
`127.0.0.1`, at the port `--bridge` was given (47810 by default). With
`--bridge 0` the editor takes a free port and logs it, at `info`:
`editor bridge listening on 127.0.0.1:<port>` — what the editor's own
tests read, so two editors started at once never meet on one port. A
request carries an `id` and a `command` tagged by `op`; the answer carries
the same `id` and either `ok` or `error`:

```json
{"id": 1, "command": {"op": "instantiate", "path": "models/crate.glb", "at": [1, 0, -2]}}
{"id": 1, "ok": {"root": "…", "entities": 3, "path": "models/crate.glb"}}
```

A connection's requests are applied one at a time, in order, each in an
editor frame, so an edit lands in the undo history as the person's do. In
Rust, `fanalor_bridge::BridgeClient` sends a `fanalor_bridge::Command` and
waits for its answer; the editor's `tests/place3d.rs` replays 0.5's 3D
script that way (open, place a model, move it, play, stop, undo, cut a
prefab and instance it back).

The tools above send `status`, `read`, `spawn`, `delete`, `reparent`,
`rename`, `component_set`, `component_remove`, `instantiate`, `select`,
`undo`, `redo`, `save`, `open`, `new`, `play`, `pause`, `step`, `stop`,
`input`, `profile`, `view_camera_3d` and `screenshot`. The bridge also
takes what no tool sends yet:

| `op` | What it does |
| --- | --- |
| `drag` | What a gizmo drag of `entity` with `tool` (`move`, `rotate`, `scale`) from `from` to `to` does, snapped as the viewport's would be, one undo entry: `[x, y]` points for a 2D entity, `[x, y, z]` for a 3D one, by the handle `axis` names (`x`, `y`, `z`, `xy`, `yz`, `xz`, `view`) in `space` `global` or `local` |
| `camera_inset` | The selected `Camera3D`'s picture, as the 3D view's inset shows it, as PNG |
| `thumbnails` | The asset browser's thumbnails: how many were `drawn` by their generator and `read` from the disk cache (`.fanalor/thumbnails/`), the `most_drawn_in_a_frame`, how many are `shown`, and the frames the first was asked for (`first_asked`) and the last arrived in (`last_shown`) (stage 183) |
| `snap` | The grid and snapping: `enabled`, `step`, `angle`, `scale` and `align` (a 3D surface snap stands what it places up along the normal) set when given, all answered |
| `snap_3d` | A 3D snap to what is drawn, one undo entry: `mode` `floor` drops `entity` (the selection when none) straight down onto the mesh below by its world box, answering `moved`, `nothing_below`, `unwritten` (under a parent scaled to nothing) and the Console line `said`; `surface` sets `entity` on the mesh under the point `to` as the 3D view's camera sees it; `vertex` moves `entity` so its vertex nearest `from` lands on another mesh's vertex nearest `to` (each within 12 points of a 1280 × 720 view); `surface` and `vertex` answer its world `translation` and `rotation`. An unknown `mode`, or a named entity with no `Transform3D`, is refused |
| `ragdoll_create` | **Create ragdoll** on `entity` — a `Skin3D` or a model's root: a `Ragdoll3D` with a bone for each joint that gets one, sized from the skeleton (stage 177b), one undo entry `AI: create ragdoll`; answers the entity and its `bones`, or why none was made (no skin, no joints) |
| `prefab_create` | `entity` and everything under it written to the asset browser's folder as a prefab, and made an instance of it, as **Create prefab from selection** does; answers the new file's path |
| `prefab_open` / `prefab_close` | A prefab opened on its own (by `path`, or the instance `entity` is part of) and back, as prefab mode does |
| `prefab_open_in_context` / `prefab_context` | The prefab of the 3D instance `entity` opened in context — the scene drawn around it at half strength where the instance stood, never picked or saved, standing so the instance's root lands on the prefab's as saved, turn and scale and all; play stopped first — and that scene shown or hidden (`shown`); `status`'s `prefab_context` says which, its `side_worlds` how many such scenes are open (stage 182) |
| `prefab_variant` | A variant of the prefab or glTF model at `path` written beside it (`crate.glb` → `crate Variant.prefab.ron`: the model's instance as its root, where components are added) |
| `prefab_apply` / `prefab_revert` | The inspector's **Apply to prefab** on the instance `entity` is part of (refused for a model's own instance), and **Revert** of `entity`'s override of `component` — or, with none, of the whole instance it is the root of; one undo entry each |
| `view_click_3d` | A click on the 3D view at `at`, a share of it from its top left, taken next frame as the mouse's: what is under it selected, or the selection cleared; `status` shows the result once the pick lands |
| `console` | The Console's lines at `level` or louder holding `filter`, the `last` few |
| `settings` | A project settings file — `input`, `layers`, `buses`, `render` or `build` — read, or with `text` checked and saved |
| `hierarchy_search` / `asset_search` | The hierarchy's or the asset browser's search box, and what it matches |
| `net_play` | Network play: the clients Play starts, the link's latency, jitter, loss and bandwidth, live; answers each end's replicated entities, of each dimension too |
| `pack_atlas`, `atlas_open`, `atlas_read`, `atlas_slice`, `atlas_region`, `atlas_undo`, `atlas_redo`, `atlas_save` | The asset browser's **Pack into atlas** and the Atlas Editor |
| `tile_pick`, `tile_stamp`, `tile_paint`, `tile_read` | The Tile Palette and a paint stroke on a tilemap layer |
| `game_view` | The game view (`show: true`) or the scene view (`false`), as the toolbar switches them, or neither when left out; answers which shows, where the viewport was last drawn in the window (`viewport`, `[x, y, w, h]` pixels), its `hud_scale`, and whether it was the game's screen (`game_screen`: playing on the game view) — what a tool moving the real pointer aims with (stage 167) |

A picture the GPU does not hand back — `screenshot`, `camera_inset`,
`run_scene`'s screenshot — answers an error saying why, never a black
image (stage 164).

Each command's fields are documented on `fanalor_bridge::Command`.

## Safety

Local only: stdio to the client that started it; the editor bridge is off
unless `--bridge` is given and listens on the loopback interface only. Every path is an asset path
inside the asset root — `..`, absolute paths and links out of the root are
refused. Tools that delete or overwrite say so in their descriptions. cargo is
only ever run with arguments the server builds from checked names.
