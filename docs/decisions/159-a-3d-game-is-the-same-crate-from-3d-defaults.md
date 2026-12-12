# A 3D game is the same crate from 3D defaults, and records nothing of it (stage 159)

The 3D side of *A new game is a crate in the engine's workspace, made from
a template* (d110, stage 78). `cargo xtask new-game NAME --3d` writes the
same crate as `new-game NAME` — the same `Cargo.toml`, `build.ron`,
`src/main.rs`, `README.md`, options and lobby screens and lobby test —
with six files of its own where the 2D game has three (`src/lib.rs`,
`tests/plugin.rs`, the scene) — `crates/xtask/template/3d/`:

- **`assets/scenes/main.ron`**: a `Player` with a `CharacterBody3D` and a
  capsule `Collider3D` (1.8 m by 0.6 m), a `builtin:capsule` mesh under it
  as its model; a floor (a 30 m slab, a static `Collider3D` and no body); a
  `Camera3D` with a `CameraFollow3D` on the player's shoulder (third
  person, 4 m, its look actions named) and an `AudioListener`; a
  `DirectionalLight3D` casting shadows; an `Environment3D` gradient sky
  and ambient; three dynamic `RigidBody3D` crates, stacked, that the
  character pushes (`push_force` 30 N, 5 kg each). Written as an editor
  save writes it, so `migrate --check` passes over a game just made.
- **`assets/default.input.ron`**: the engine's map, with `look_left`,
  `look_right`, `look_up` and `look_down` on the right stick, the four
  `mouse_look_*` on the mouse's motion (`scale` 0.002, Y up as the
  stick's), and `jump` without W and Up, which walk forward in 3D.
- **`src/lib.rs`**: in `fixed_update`, the move actions on the following
  rig's `flat_basis()` (down −Z with no rig), times `Player::speed`, with
  gravity, through `move_and_slide`; the velocity kept on `Player`
  (`#[serde(skip)]`), only from a move that happened: when
  `move_and_slide` moves nothing (no `CharacterBody3D`, no convex
  collider) the stored velocity is left as it was, rather than gravity
  piling up in it for a fall the character never takes. In `update`, a left click locks and hides the cursor, the `pause`
  action lets it go, the mouse looks turn the rig while the cursor is
  held, and the meshes under the character face the rig's `yaw()`. `start` says once of each `Player`
  with no `CharacterBody3D` that it cannot walk.
- **`assets/default.render.ron`**: `physics_interpolation: true`, so the
  character and the crates are drawn between their steps under a
  following camera (decision 150).
- **`editor.ron`**: `default_view: D3` (decision 145).
- **`tests/plugin.rs`**: loads the library as the editor does, turns the
  camera with the right stick, holds W, and checks where the character
  went; and checks the mouse turns the camera only while a click holds
  the cursor, the stick either way.

A 3D game copies none of the engine's input map (its own replaces it);
it copies the rest the 2D game does — the options and lobby screens
unchanged (neither template has a HUD prefab of its own) — and the 2D
game's `sprites/checker.png` too, which its own scene does not use (see
below). The stage adds no component, file
format or hot path: nothing for the inspector, the registry, `migrate`
or the benchmarks.

## Only defaults: nothing records the dimension

The manifest, the crate and the code a game ships carry no mark of the
dimension it was made with. `build.ron` is byte for byte the 2D game's,
so `dist`, `dist --web` and the editor's `--game` treat both alike. A 2D
game adds a 3D scene by saving one — the editor opens a scene holding a
`Transform3D` in the 3D view whatever `editor.ron` says — and a 3D game
adds a 2D menu the same way; `editor.ron` is a default for a scene with
nothing 3D in it, not a record. This is Unity's shape: its 2D and 3D
project templates differ only in defaults (editor mode, import settings,
the first scene), and either project uses the other's components. Godot
has one project kind and picks the editor's main screen by the edited
scene's root; Unreal's templates (Third Person, Top Down, 2D Side
Scroller) are starting content in one project format. A `mode` field the
engine would branch on is what all three avoid, and what CLAUDE.md's
"2D and 3D are parallel subsystems" rules out: the two share the crate,
the loop and the editor.

Either game takes the other's first scene as it is, assets included. The
3D scene names no file (its meshes are `builtin:`); the 2D scene's sprite
is `sprites/checker.png`, so a 3D game copies that texture too — 710
bytes — rather than a guide telling a person which files to bring with a
scene. Copying it beats the note because a note is read after the scene
shows a missing texture, and a 3D game's first 2D menu is likely to start
from the 2D game's scene. What a scene's code reads is the game's, not
the scene's: the 3D scene's camera names the stick's look actions, which
a 2D game's input map lacks until it adds them (the camera holds its aim
until then), and the 2D game's `Player` is the 2D game's component, not
the 3D one's.

## The stick turns the camera itself; the game adds the mouse while it holds the cursor

Decision 152 offers a game two ways to turn a `CameraFollow3D`: the rig
reads the look actions it names, once a frame after the pose blend, or
the game calls `turn` from `update`. The template uses both, one per
device, because they are not alike in when they may look.

The right stick may turn the camera at any time, so the rig reads it:
the scene names `look_left`, `look_right`, `look_up` and `look_down` —
the stick alone — and the inspector tunes look speed and pitch limits
with no code, and the camera turns in the editor's play without the game.

The mouse may turn it only while the cursor is held. Stage 151 hands the
mouse's raw motion to the input whenever a game's own window has the
focus, held cursor or not (in the editor, only while the game view holds
it): a game may want the motion with the cursor free — a strategy game's
camera dragged by the mouse — so the engine does not gate it, and the
template does. Bound beside the stick on the rig's actions, the motion
turned the camera while a free cursor crossed the window. So the mouse
has actions of its own (`mouse_look_*`), which no rig names; the game
reads them in `update` while `cursor_grab()` holds the cursor and
`cursor_grab_wanted()` has not let go of it this frame, and passes them
to `turn` scaled by the rig's own `look_speed` — one setting for both
devices. The frame of the click itself does not turn (the grab is
carried out at the frame's end), nor does the frame `pause` lets go in.

`turn` before the rig's first frame starts from looking down −z, which
would throw away the camera's aim as the author placed it — after a
scene change or a reload with the cursor still held. The game turns a
rig only once its `state` is no longer the default one (the first frame
has taken the aim). Separate actions read by the game beat the other
shapes: swapping the rig's `look` field as the cursor is held and let go
would edit what the scene saved; `look: None` with the game turning by
both devices would lose the stick in the editor's inspector and need the
same first-frame guard for the stick too; and a binding cannot be
conditional on the cursor without a change to the engine, which stage
151 deliberately left to the game. The game drives the rest from the rig
— the walk from `flat_basis()` in the fixed tick, the model's facing
from `yaw()` once a frame (a frame behind a stick turn, decision 152's
*Facing*; a mouse turn, made in `update`, is faced the same frame).

The rig is found by its `target`: the camera following the player's
`SceneId`, not the first camera in the world, so a second camera (a
minimap, a cutscene) is never the one the walk follows.

## The listener is on the camera, and the engine does not guess one

158's review asked whether the 3D scene puts an `AudioListener` on the
`Camera3D`, or the engine falls back to the active `Camera3D` when no 3D
listener exists, as Godot does (its current `Camera3D` hears when no
`AudioListener3D` is current). The template puts it on the camera, and
the engine keeps no fallback. Decision 158 made each dimension's ears an
entity the editor shows (the ear icon) and a scene saves; a fallback
would be ears nobody placed, missing from the hierarchy and the file, and
a second rule for which camera hears when several draw. Unity's default
scene does what this template does — the Main Camera carries the
`AudioListener` — and warns when a scene has none, as 158's
missing-listener line does. Stage 160's courtyard places its own the
same way.

## A name whose type the template's code uses is refused, per dimension

The game's type (`MyGame` from `my-game`) is declared at its crate's root
and imported into `src/main.rs`, so it shares a namespace with what
those files import, declare and read from the prelude. `new-game world
--3d` wrote a `pub struct World;` beside `use fanalor_ecs::World` and did
not compile (E0255); 0.4 refused only `Game`, `Tick`, `Player` and `App`.
`create` now refuses, before writing anything, a name whose type the
dimension's code spells — read from the template's own text
(`new_game/reserved.rs`): every capitalised identifier in the files that
hold `{{type}}`, outside comments and strings and not after a path's
`::` but in a `use` (`Vec3::ZERO` brings no `ZERO` into scope), and
`Self`. Read, not listed, so a name the template starts using is refused
the day it does; the error names the type and the dimension, and a 2D
game may still be called `world`.

Qualified paths in the 3D template (`fanalor_ecs::World` at each use)
were the other way, and would refuse fewer names. They were not taken:
the 2D template must stay 0.4's bytes (its pin), so 2D needs the refusal
anyway; the prelude's names the code reads (`Default`, `Some`, `Vec`,
`String`) and the template's own `Player` collide whatever the imports
are, so 3D would need it too; and a template is the first code a person
reads, where `Vec3` reads better than `fanalor_render::glam::Vec3` six
times over. One rule for both dimensions, at the cost of a dozen names
in each.

## Pinned by

`crates/xtask/src/new_game/tests/` (`names.rs`, `both.rs`, `two_d.rs`, `three_d.rs`):

- `a_new_game_has_every_file_filled_in_and_packages_as_it_is`, for both
  dimensions: no placeholder left, every asset copied, `dist::plan` and
  `web::plan` take the manifest as it is, and the pack `dist --web` ships
  holds every asset the template wrote or copied; never written over a
  game.
- `the_2d_template_is_0_4_s_with_132_s_renames`: each file `new-game
  my-game` writes, by its 64-bit FNV-1a digest, as main (fa00061) wrote
  it — 0.4's template with stage 132's renames, the project's rename and
  `open_built` — and the assets it copies, in order; no `editor.ron` and
  no render settings in a 2D game.
- `nothing_records_the_dimension_a_game_was_made_with`: the shared files
  of a 2D and a 3D game of one name are the same bytes; each game takes
  the other's first scene as a scene of its own — every asset file it
  names (each `AssetPath`, each mesh that is a file) is under the game's
  assets, it reads as an editor saves it, and it is packaged.
- `the_3d_input_map_is_the_engine_s_with_look_actions`: read by
  `ActionMap::from_ron`, every engine action bound alike but `jump`
  (without W and Up), and exactly eight looks: each `look_*` the right
  stick alone, each `mouse_look_*` the mouse's motion alone at 0.002, Y
  up.
- `a_3d_game_draws_bodies_between_steps_and_opens_in_the_3d_view`: the
  engine's `parse_render_settings` reads `physics_interpolation` on;
  `editor.ron` reads as the editor's `(version: 1, default_view: D3)`; the
  scene holds what the checklist names, by each type's `NAME`.
- `a_new_game_s_scenes_are_as_an_editor_saves_them`, for both dimensions.
- `a_name_whose_type_the_template_uses_is_refused_in_that_dimension`
  (`tests/names.rs`): the names the review found colliding (`World`,
  `Entity`, `Quat`, `Vec3`, `SceneId`, `CursorGrab`, `MouseButton` in 3D;
  `Vec2`, `Serialize`, `Deserialize`, `ComponentRegistry` in 2D) and the
  prelude's are read as reserved, comment words and path tails are not;
  every reserved name a package can spell is refused with the type named,
  writing nothing; `world` and `vec3` still make 2D games.

The generated game's own `tests/plugin.rs` (`crates/xtask/template/3d/`),
run in CI as `ci-game-3d` beside `ci-game` (tests and clippy), and by
`cargo xtask guide` as `my-3d-game` (chapter 3) and its web build
(chapter 7):

- the camera carries an active `AudioListener`;
- 10 frames of the right stick turn the camera more than 10° (28.65°
  measured);
- 60 frames of W at 60 Hz walk the character more than 2 m (4.00 m) within
  2° of the camera's level forward (0.0000° measured);
- 10 frames of the mouse moving 5 counts a frame turn the camera less than
  0.01° with the cursor free, more than 10° once a click holds it (17.19°
  measured), and less than 0.01° again after `pause`; the right stick
  turns it more than 10° free and held.

## Not yet

- A 3D game on a touch screen: the engine's map gives the bottom-left
  stick only left and right, and the 3D map binds no touch to the looks,
  so a phone strafes but neither walks forward nor turns. *Stage 170b*:
  the stick walks forward and back (170a), a drag on the right half
  looks and a button inside it jumps
  (docs/decisions/170b-the-templates-play-on-a-phone-and-jump-off-the-floor.md).
- A jump in either template. *Stage 170b*: both jump off the floor, and
  the 2D template is a side-view character; its pin is re-digested.
- A game in a repository of its own (d110's *Not yet*).
- A positional one-shot for footsteps (stage 160).
