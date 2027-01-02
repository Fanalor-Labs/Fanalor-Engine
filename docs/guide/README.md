# The Fanalor guide

From a clean machine to a game in a browser. Read in order the first time; each chapter stands alone after that.

0. [Starting with Fanalor Hub](00-hub.md) — the project manager: a project
   of your own pinned to an engine version, made, opened, upgraded, with
   no `cargo` typed.
1. [Install](01-install.md) — the toolchain, the system packages, the editor.
2. [A first scene](02-first-scene.md) — sprites, the inspector, saving, playing;
   editing many at once, search, the asset browser's thumbnails, prefabs
   and variants, atlases, tilemaps, cameras that follow, frame a group,
   shake and turn.
3. [A first game](03-first-game.md) — a game crate: components, turns, hot
   reload; a 3D game from `--3d`; a game in a repository of its own and
   upgrading its engine; coming from 0.4 (the renames,
   `cargo xtask migrate`), from 0.5 and from 0.6.
4. [Physics](04-physics.md) — bodies, colliders, contacts, characters that push
   and climb, tile shapes, joints that spring and break, paths around walls;
   in 3D, bodies and compounds, models with colliders, sleeping, characters,
   queries, fast bodies and joints; smooth motion between ticks, in both.
5. [UI](05-ui.md) — the HUD, UI panels in the 3D world and pressing
   them, controls, the window, mouse look and the cursor, an options
   screen with the 3D graphics' quality, text in other languages, rich
   text, touch.
6. [Audio](06-audio.md) — sources, 3D sound, one-shots at an entity, buses,
   streamed music, effects.
7. [Export](07-export.md) — a native build and a web build, 2D or 3D, and a
   networked game's server beside it.
8. [Networking](08-networking.md) — sessions, replication, interest, prediction,
   lag compensation, 3D and the courtyard's match, a lobby, LAN discovery,
   the editor's network play.
9. [Effects and animation](09-effects-and-animation.md) — 2D particles, lines
   and trails, state machines and crossfades, blend trees, layers, recording keys,
   events on clips, 3D properties, bones, skinned sprites.
10. [Big worlds](10-big-worlds.md) — regions streamed around the player, loading screens.
11. [Lights, post-processing and materials](11-lights-and-materials.md) — the
    ambient, point and spot lights, shadows, normal maps, light layers,
    grading and bloom, sprite materials in WGSL.
12. [Working with an AI client](12-ai-tools.md) — the MCP server on the
    project's files, and on a running editor, in 2D and 3D.
13. [3D](13-3d.md) — the 3D world's coordinates, `Transform3D`, parenting in
    two dimensions, cameras and meshes, surface materials standard and
    custom, textures with layers and a ground of them, lights, light units
    and exposure, shadows of suns and lamps, skies and image-based light,
    ambient occlusion, one frame of both worlds, the graphics' quality, 2D
    inside 3D and clicks in the world, decals, fire, smoke, dust and sparks,
    the editor's 3D view with snapping and a ragdoll from its skeleton, a
    third-person camera, and the courtyard sample.
14. [Models](14-models.md) — glTF files: naming a model's parts, what is read
    and what is refused, instances that follow their file, a model's
    variant and a prefab edited where it stands, import settings and
    colliders by name, a model's animations, skinned characters, reaching
    and looking (IK), falling as a ragdoll.

Five sample games sit beside the engine in `games/`: `platformer`
(a walker, coins, crates to push, a goal), `breakout` (physics and
collision events) and `dodge` (timers, tweens and sensors); `arena`,
networked (two to four players over UDP or WebSockets, a lobby first,
shots tested where the shooter saw them); and `courtyard`, in 3D (a
third-person yard of crates, a hinged door, gems and a tower, alone or
networked: chapters 13 and 8). Each is a crate this guide's third chapter
makes from scratch, grown.

The commands in a shell block under a `<!-- ci -->` line are run by CI on
every change (`cargo xtask guide`), in order: if this guide stops working,
the build says so.

Working on the engine itself rather than a game? [CONTRIBUTING.md](../../CONTRIBUTING.md)
has the setup, the checks and the pull request flow, and
[docs/CONVENTIONS.md](../CONVENTIONS.md) the naming rules and the benchmarks.
