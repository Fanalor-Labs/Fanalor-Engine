# 3. A first game

A game's code is a crate in `games/`: a library the editor loads, plays and
reloads while you edit it, and a binary that ships.

<!-- ci -->
```sh
cargo xtask new-game my-game --title "My Game"
cargo test -p my-game
```

`new-game` writes `games/my-game/`: its `Cargo.toml`, `src/lib.rs`, a
`src/start.rs` that opens the window and a `src/main.rs` that calls it, a
first scene in `assets/scenes/main.ron`, the engine's
starting assets — among them the options and lobby screens
([chapter 5](05-ui.md#an-options-screen),
[chapter 8](08-networking.md#before-the-match-a-lobby)) — a `build.ron`,
and tests: one loads the library as the editor does, one walks the lobby
screen from host to start. Their passing means the game builds and plays.

A name the workspace already uses is refused before anything is written —
a package (`fanalor-core`), a library or a binary (`xtask`,
`courtyard-server`), a dependency every game gets (`log`, `serde`) or any
package in `Cargo.lock` (`glam`) — as are the names cargo forbids a binary
(`deps`, `build`, `examples`, `incremental`), Windows a folder (`con`,
`nul`, `com1`, …) and Rust a crate its code names — a keyword (`fn`,
`self`, `gen`) or a crate of the built-in library (`std`, `core`,
`test`): a game of such a name would break or confuse the workspace's
build, or not build itself. The error says what uses it. A name that
only contains one is fine: `fn2`, `my-std`, `test-game`.

## The game

The first scene, `assets/scenes/main.ron`, is seen from the side: a
`Player` that is a `CharacterBody2D` with a box `Collider2D`, standing on
a `Floor` whose `Collider2D` has no body (so it never moves), a
`Camera2D` and a title. The character walks left and right, falls by the
world's gravity and jumps off the floor — the shape of Godot's
`CharacterBody2D` platformer script. On a touch screen a thumb slid in
the bottom-left walks and a finger in the bottom-right jumps: the
engine's input map, copied to `assets/default.input.ron`, binds them
(chapter 5, *Touch*).

`src/lib.rs` holds one value implementing `fanalor_core::Game`:

```rust
#[derive(Default)]
pub struct MyGame;

impl Game for MyGame {
    fn register(&self, registry: &mut ComponentRegistry) {
        registry.register::<Player>(Player::NAME).with_template();
    }

    fn update(&mut self, tick: &mut Tick<'_>) {
        // A press is an edge, seen in one frame: kept for the next step.
        if tick.input.action("jump").pressed() {
            for (_, player) in tick.world.query_mut::<Player>() {
                player.jump = true;
            }
        }
    }

    fn fixed_update(&mut self, tick: &mut Tick<'_>) {
        let walk = tick.input.action_axis("move_left", "move_right").clamp(-1.0, 1.0);
        let players: Vec<(Entity, Player)> =
            tick.world.query::<Player>().map(|(e, p)| (e, *p)).collect();
        for (entity, player) in players {
            let mut velocity = Vec2::new(walk * player.speed, player.velocity.y);
            velocity += tick.gravity * tick.delta;
            let on_floor = tick
                .world
                .get::<CharacterBody2D>(entity)
                .is_some_and(CharacterBody2D::is_on_floor);
            if player.jump && on_floor {
                velocity.y = player.jump_speed;
            }
            let slide = move_and_slide(tick.world, entity, velocity, tick.delta);
            if let Some(player) = tick.world.get_mut::<Player>(entity) {
                player.jump = false;
                if let Some(slide) = slide {
                    player.velocity = slide.velocity;
                }
            }
        }
    }
}

fanalor_core::export_game!(MyGame);
```

- **`move_and_slide`** moves the character by a velocity for a step,
  stops it at what it meets and slides it along, and says what it
  touched: whether it ended on a floor is the component's `is_on_floor`
  from then on. The velocity it hands back — a fall stopped by the floor,
  a jump by a ceiling — is kept on the `Player` for the next step.
- **The jump** is asked for in `update`, where a press is seen, and done
  in `fixed_update`, only from the floor: a press in the air is
  forgotten, so there is no second jump. `jump_speed` 6 rises 1.885
  units under the default gravity, `tick.gravity` (chapter 4), at 60
  steps a second.

- **`register`** names the game's components, so scenes can hold them and
  the inspector can add and edit them. The name is what a scene file
  stores; write it once, as the type's `NAME` const, so renaming one is a
  single line. A component is any `Serialize +
  Deserialize` struct; state that must survive a reload — a score — lives
  on one.
- **`update`** runs once a frame: read input edges (`pressed()`), update
  text. **`fixed_update`** runs once a physics step: move things, read
  collision events. **`start`** runs once, when play begins.
  **`late_update`** runs once a frame after the animations have posed
  the characters and the physics has stepped, just before the camera
  follows: where IK targets are placed (chapter 14, "Reaching and
  looking"). An `App` without a `Game` installs the same three turns as
  closures: `with_update`, `with_fixed_update`, `with_late_update`.
- **`tick`** is everything a turn may touch: `world` (query, spawn,
  despawn), `input` (actions from `assets/default.input.ron`) and
  `actions` (the map itself, to rebind), `events` (collisions), `audio`,
  `ui` (what was clicked), `tween`/`after`/`every` (tweens and timers),
  `locale` (the language), `saves`, `window` (fullscreen, size, vsync),
  `net` (chapter 8), and scene changes and streamed worlds (chapter 10).

## In the editor

```sh
cargo build -p fanalor-editor -p my-game
cargo run -p fanalor-editor -- --game games/my-game/build.ron scenes/main.ron
```

Press Play: the editor runs your game. Leave it playing, change a number in
`src/lib.rs` and save — the editor rebuilds the crate and swaps the new
code in mid-play, the scene carried across. A build error is shown along
the top of the view, in full in the Game menu, and the last good code keeps
running. If it says to close the editor and open it again, the game was
rebuilt against engine code this editor was not built with: close it and
run the two commands above again, which build the editor and the game
together before the editor starts. The Hub's Open does the same for a
project it opens; an editor executable started on its own is not rebuilt.

The editor and the game must be built together (`-p fanalor-editor -p
my-game`): the editor checks a library was built by the same compiler,
engine and settings before it loads it, and says why when it refuses.

## Run it on its own

```sh
cargo run -p my-game
```

## A 3D game

`--3d` starts the game from 3D defaults instead:

<!-- ci -->
```sh
cargo xtask new-game my-3d-game --3d --title "My 3D Game"
cargo test -p my-3d-game
```

The crate is the same shape — the same `Cargo.toml`, `build.ron`,
`src/start.rs`, `src/main.rs`, options and lobby screens and lobby test — and these differ:

- **`assets/scenes/main.ron`** is 3D: a `Player` walking as a
  `CharacterBody3D` (a capsule collider, and a capsule mesh under it as its
  model) on a floor with a static collider, a `Camera3D` on its shoulder
  through `CameraFollow3D` with the `AudioListener` on it (so 3D sound is
  heard from the camera, chapter 6), a `DirectionalLight3D` casting shadows,
  an `Environment3D` sky, and three `RigidBody3D` crates to push over.
- **`assets/default.input.ron`** adds `look_left`, `look_right`, `look_up`
  and `look_down` on the right stick and on a finger dragged on the right
  half (`TouchDrag`), and `mouse_look_left`, `mouse_look_right`,
  `mouse_look_up` and `mouse_look_down` on the mouse's motion (chapter 5,
  *Mouse look* and *Touch*); `jump` leaves W and Up to walking forward,
  and on a touch screen is a button low in the right half,
  `Touch(Area(left: 75, top: 55, width: 20, height: 35), Hold)` — a finger
  on it jumps and does not look. The bottom-left thumb walks, forward and
  back as well as sideways.
- **`src/lib.rs`** walks the character where the camera looks: the move
  actions on the camera's level forward and right, and gravity, through
  `move_and_slide`; it jumps off the floor at `jump_speed`, 4.5 m/s
  (about a metre), as the 2D game does. The camera turns itself by the
  look actions, which its `CameraFollow3D` names. A click holds and
  hides the cursor, and `pause` (Escape) lets it go; only while it is
  held does the game turn the camera by the mouse's look actions too, so
  a free cursor points at things without turning the view. The game
  reads the camera's turn, and faces the model under the capsule the
  same way once a frame.
- **`assets/default.render.ron`** turns on `physics_interpolation`, so the
  character and the crates are drawn between their physics steps and the
  following camera does not judder (chapter 4, *Smooth motion*).
- **`editor.ron`**, beside `build.ron`, opens a scene the editor has not
  shown before in the 3D view (`default_view: D3`).
- **`tests/plugin.rs`** turns the camera with the right stick, holds W,
  and checks the character walked within 2° of where the camera looks;
  checks the mouse turns the camera only while a click holds the cursor,
  and the stick turns it either way; that a jump rises about a metre,
  lands where it left and is not done again in the air; and plays the
  same on a 1200 × 600 touch screen — a drag turns the camera, the thumb
  walks where it looks, the button jumps without turning it.

The walk and the jump, from `fixed_update`:

```rust
let (forward, right) = rig_following(tick.world, entity)
    .and_then(|rig| tick.world.get::<CameraFollow3D>(rig))
    .map_or((Vec3::NEG_Z, Vec3::X), CameraFollow3D::flat_basis);
let walk = (forward * stick.y + right * stick.x) * player.speed;
let mut velocity = Vec3::new(walk.x, player.velocity.y, walk.z);
velocity += tick.gravity_3d * tick.delta;
let on_floor = tick
    .world
    .get::<CharacterBody3D>(entity)
    .is_some_and(CharacterBody3D::is_on_floor);
if player.jump && on_floor {
    velocity.y = player.jump_speed;
}
let slide = move_and_slide(tick.world, tick.physics_3d, entity, velocity, tick.delta);
if let Some(player) = tick.world.get_mut::<Player>(entity) {
    player.jump = false;
    // Kept only from a move that happened.
    if let Some(slide) = slide {
        player.velocity = slide.velocity;
    }
}
```

Only the defaults differ: nothing in the game records which way it was
made. A 3D game can add 2D scenes — a menu, a level of its own — and a 2D
game 3D ones. A 3D game has the 2D game's `sprites/checker.png` too, so
the 2D game's first scene works in it as it is; a 2D game taking the 3D
scene adds the four `look_*` actions to its input map for the camera to
turn. It has a ground of grass, earth, rock and sand too,
`materials/ground.material.ron`, for a plane of your level (chapter 13, *A
ground of layers*). The editor opens a scene with 3D in it in the 3D view, any
other in `editor.ron`'s view (2D without one), and every scene after in
the view it was last shown in. Chapter 13 has the rest of 3D, chapter 4
its physics.

## A game in a repository of its own

A game in `games/` lives in the engine's repository. A game you keep in a
repository of its own — private, on its own history, taking the engine
by a release — is made with `--standalone` and a folder beside the
engine (one inside the engine's repository is refused):

```sh
cargo xtask new-game my-game --standalone ../my-game --engine-path .   # --3d for 3D
cd ../my-game && git init
```

Without `--engine-path`, the game takes the engine from its repository at
the tag of the release this checkout is (`tag = "v0.7.0"`), the form a
game ships with, and Fanalor Hub's. The command above takes the engine
from this checkout by its path instead, as engine work does: it builds
before a release's tag is published, and with the checkout's own changes.
On the way to a release whose tag is not out, the form without it is
refused; so is an `--engine-path` to an engine of another minor, which may
not read what this checkout writes: run `new-game` in that checkout.

The folder is a workspace of its own: `game/` (the game above, its
manifest `game/build.ron`), `editor/` (the engine's editor, built here),
`xtask/` (`cargo xtask dist`, `dist --web`, `pack`, `pack-atlas`,
`migrate`), `mcp/` with its `.mcp.json`, a README, a `CLAUDE.md` and a CI
workflow. Its root `Cargo.toml` takes every `fanalor-*` crate from the
engine, and the third-party crates, profiles and `Cargo.lock` the engine
was tested with.

```sh
cargo run -p my-game                                        # play it
cargo build                                                 # the game and its editor, together
cargo run -p my-game-editor -- --game game/build.ron scenes/main.ron
cargo xtask dist                                            # dist/My Game/
```

The editor is built in the game's workspace because it loads the game's
library, and the two must be one build: built apart, every engine type
differs and the editor refuses the library, saying why. A plain `cargo
build` (or `test`, or `run`) is the pair — the root manifest's
`default-members` — and the editor's title names the engine's version.
Each member is named after the game (`my-game-editor`, `my-game-xtask`,
`my-game-mcp`), so two games never build a package of the same name.

`cargo build --workspace` builds the tools too, and they turn on engine
features the editor is built without: the game's library it leaves is not
the editor's build. The editor then builds the game with itself when it
opens it — a minute, once — so build the pair before playing, not the
workspace.

With `--engine-path <engine>`, every `fanalor-*` crate is taken from that
checkout by its path (`path = "<engine>/crates/…"`): an edit to the engine
is in the game's next build, for working on both at once.

### Upgrading the engine

When the game needs something the engine lacks, it is added to the
engine and released; the game then moves to that release:

1. In the root `Cargo.toml`, change the `tag` on every `fanalor-*` line
   to the new one (`tag = "v0.7.0"`) — they move together. (With
   `--engine-path`, check the release out in the engine's checkout
   instead.)
2. `cargo xtask migrate` — the scenes, prefabs and clips to the new
   format (`--check` says whether any need it).
3. `cargo build`; what it stops at, the release's notes say how to change
   (each **Breaking** entry, and a "Migrating from" section when a release
   breaks much), listed in the engine's `CHANGELOG.md`.
4. `cargo test`, and play it in the editor.

Not `cargo update`: moving the tag re-locks the engine's crates alone,
while `cargo update` moves every crate the game uses to the newest its
manifests allow, past the versions the release was tested with.

## Coming from 0.4

First, 0.4 was called Voltra, and 0.5 is the first release named Fanalor,
with no aliases left behind: every `voltra-*` crate in a game's
`Cargo.toml` is `fanalor-*` and every `voltra_*::` path `fanalor_*::`; the
binaries are `fanalor-editor`, `fanalor-player`, `fanalor-server` and
`fanalor-mcp`; and the environment variables `VOLTRA_ASSET_ROOT`,
`VOLTRA_SAVE_DIR`, `VOLTRA_KEEP_SCRATCH` and `VOLTRA_BLESS` are
`FANALOR_ASSET_ROOT`, `FANALOR_SAVE_DIR`, `FANALOR_KEEP_SCRATCH` and
`FANALOR_BLESS`.

Then, 0.5 adds 3D beside 2D, and a 2D type whose 3D twin arrives is named
for its dimension: `Transform` is `Transform2D`, the scene's `Camera` is
`Camera2D`, `Sprite` is `Sprite2D`, `RigidBody` and `Collider` are `RigidBody2D` and
`Collider2D`, `CharacterContact` is `CharacterContact2D`,
`WorldTransforms` is `WorldTransforms2D`, and the hierarchy's
`world_matrix`, `world_transform`, `set_world_transform` and
`parent_matrix` end in `_2d`. In `fanalor-render`, `Camera2D` is `View2D`,
`Vertex` is `Vertex2D` and `Mesh` is `Mesh2D`. The 2D physics crate is
`fanalor-physics2d` (it was `voltra-physics`; a crate naming it in its
`Cargo.toml` changes that line), and its types carry `2D` too:
`PhysicsWorld2D`, `CollisionEvent2D`, `Contact2D`, `JointBroken2D`,
`RayHit2D`, `ShapeHit2D`, `Slide2D`, `PoseHistory2D`, `Rewound2D`. 0.5
kept the old names as deprecated aliases, warning with the new one; 0.6
removed them, so code still on a 0.4 name no longer compiles — the
compiler's "cannot find" is the line to rename, to the name above.

0.5's scene files were version 2: the same file with the components
under their new names. 0.6's are version 3 and 0.7's version 4, which is
what `migrate` writes, whatever version a file was. A 0.4 scene, prefab
or clip still loads — renamed as it is read, overrides included — and the
editor says in the Console that its next save writes the current version.
To rewrite a whole project at once:

```sh
cargo xtask migrate              # every build.ron's asset root
cargo xtask migrate my/assets    # or a folder
cargo xtask migrate --check      # list what is out of date, change nothing
```

A file is rewritten as an editor save writes it: its leading comments are
kept, any comment inside it is dropped, and `--check` lists a current
file written by hand that a save would write differently, too. A
component the engine does not know — a game's own — is written back as it
was. The engine keeps a few 0.4 files among its tests; migrated in a copy,
they come out as the current version under the new names, and
`--check` is then clean:

<!-- ci -->
```sh
rm -rf target/guide-0.4 && mkdir -p target
cp -r crates/fanalor-scene/tests/fixtures/v1 target/guide-0.4
cargo xtask migrate target/guide-0.4
cargo xtask migrate target/guide-0.4 --check
grep -q '"Transform2D"' target/guide-0.4/scene.ron
grep -q '"Sprite2D"' target/guide-0.4/scene.ron
```

Clip properties follow (`Translation2D`, `Rotation2D`, `Scale2D`,
`PointLight2DColor`/`Intensity`/`Radius`); the old names still read.

## Coming from 0.5

0.6 breaks the API once more, as a minor before 1.0 may, and from 0.6.0
on a patch keeps it. The 0.6.0 release's notes, listed in
[CHANGELOG.md](../../CHANGELOG.md), have a "Migrating from 0.5" section
with every edit, before and after; in short:

- Rebuild the game's library with the editor (`cargo build -p
  fanalor-editor -p my-game`): the editor refuses one built for 0.5.
- `cargo xtask migrate`: 0.6's scene files were version 3, with `TwoBoneIk`
  read as `TwoBoneIk2D`. The current ones are version 4 (below), and one run
  brings a file from either.
- The 0.4 names above no longer compile, and the other 2D types whose 3D
  twin exists carry `2D` too: `JointKind2D`, `ContactPoint2D`,
  `Touching2D`, `Shot2D`, `TwoBoneIk2D`, and the `query2d` module.
- Settings, options, config and error types are `#[non_exhaustive]`:
  build them from a constructor or `Default` (`WindowConfig::new("My
  Game")`, `PlayParams::new().with_volume(0.5)`,
  `NetConfig::default().with_protocol(PROTOCOL)`), and give a `match` on
  an engine error a `_` arm.
- The HUD size is `Settings::ui_scale`; `UiSettings` is gone.
- A model whose node names end in `-col` or start with `UCX_` (chapter
  14, "Colliders by name") now collides by them; `collision_names: false`
  in its import settings keeps it as it was.

## Coming from 0.6

0.7 changes how 3D looks and breaks only what that needed. **A 2D game changes
one name**, `ParticleEmitter`, and only if its code says it. In order:

**1. Move the engine.** In Fanalor Hub, commit the project and press
**Upgrade engine…**, `v0.7.0` ([chapter 0](00-hub.md#upgrading-the-engine)): it
moves the version, migrates and builds. A project just added is being built on
0.6 first, for nothing: **Cancel** that. By hand, it is the steps of
[Upgrading the engine](#upgrading-the-engine) above. A game in the engine's own
`games/` pulls the engine and starts from step 2.

If the build stops, it is at what step 3 is about: change that and press **Open**,
which builds again. The Hub says so, and how to go back instead.

**2. `cargo xtask migrate`**, which the Hub has run for you. Scenes and prefabs
become version 4, `"ParticleEmitter"` in them `"ParticleEmitter2D"`. 0.6 refuses a
version 4 file, so move everyone who works on the game at once. It also prints a
`by hand:` line for each material that 0.7 refuses, which step 3 is about, with the
**first** thing wrong in it: mend that and run `cargo xtask migrate --check`, again
until it names none. The Hub lists those lines under the project's build, and looks
again at each **Open**, until there are none or the Hub is closed.

**3. What no longer compiles**, or is drawn plainly with an error in the console:

- **The 2D emitter's names.** Each of these four gains `2D`, in code and wherever a
  string names the component:

  ```rust
  use fanalor_scene::ParticleEmitter;                          // 0.6
  use fanalor_scene::particles::{EmitShape, Particle, Particles};

  use fanalor_scene::ParticleEmitter2D;                        // 0.7
  use fanalor_scene::particles::{EmitShape2D, Particle2D, Particles2D};
  ```

- **A light written out in code, every field named** (`missing field
  `shadows``), gains one, as does a `StandardSurface` (`missing field
  `ambient_occlusion``). Keep the fields it lists — a light's default `layers` is
  all of them — and end it with the defaults, and the next release's field is no
  error:

  ```rust
  PointLight3D { color, energy, range, layers: 1 }                         // 0.6
  PointLight3D { color, energy, range, layers: 1, ..Default::default() }   // 0.7; SpotLight3D too
  StandardSurface { metallic: 1.0, ..StandardSurface::DEFAULT }            // 0.7; in a const too
  ```

- **A surface material with five to eight textures of its own** has four now, each
  of which may hold many pictures. Put the ones read alike in one and read each by its
  number; the `by hand:` line writes the list for you, and chapter 13 has a
  whole [before and after](13-3d.md#textures-with-layers):

  ```ron
  "grass": Color("textures/grass.png"), "rock": Color("textures/rock.png"),   // 0.6
  "albedo": Layers(Color, ["textures/grass.png", "textures/rock.png"]),       // 0.7
  ```

  ```wgsl
  textureSample(rock, surface_sampler, in.uv)          // 0.6
  textureSample(albedo, surface_sampler, in.uv, 1)     // 0.7
  ```

- **A surface shader or texture called as something of the engine's.** New in 0.7
  are `shadow3d_clip`, `decals3d` and whatever starts `lamp3d_`, `decal3d_`,
  `occlusion3d_`, `Lamp3D`, `Lamps3D`, `Decal3D`, `Decals3D` or `Occlusion3D`. Call yours
  something else, without `3d` in it, and no later release will take it.

- **A program that fills `fanalor-render`'s `Scene3D` itself**, which few games do:
  the changelog of 0.7.0 lists the fields, each with the value that draws what was
  drawn.

**4. What looks different with no error**, and the line that keeps the old look. All
but the last two are of 3D, in `default.render.ron`:

| What | To keep 0.6's |
| --- | --- |
| On a computer corners and contacts are a little darker: [ambient occlusion](13-3d.md#ambient-occlusion) | `ambient_occlusion: (enabled: false)` |
| A phone starts at low [quality](13-3d.md#the-players-graphics-quality): edges not smoothed, a shadow map of 1024 | `quality: (low: (msaa: 4, shadow_resolution: 2048))` |
| A computer's browser starts at medium: a shadow map over 2048 is drawn at 2048 | `quality: (medium: (shadow_resolution: 4096))`, or what yours is |
| A texture far away is smooth, not shimmering. A shader that jumps in its coordinates, as `fract(uv)` does, may show a line at the jump | `textureSampleGrad` there ([chapter 13](13-3d.md#one-frame-both-worlds)) |
| The options screen has a **Graphics** row, and is shorter | nothing: a game's own copy of `options.prefab.ron` stays as it is. For the row, copy the `Graphics quality` entity from the engine's |
| A dropdown's label is in the middle of its button's height, not at the top | nothing does |

Then `cargo test`, and play it in the editor.

## Test it

`tests/plugin.rs` plays the scene headless: a key held walks the player
right, a jump rises more than a unit and lands where it left, once
however often it is pressed in the air, a press in a frame that runs no
physics step (at 120 frames a second) still jumps, and a thumb and a
finger on a 1200 × 600 screen do the same. `fanalor_core::Headless` runs any scene
without a window: step it, press actions, feed it touches and a screen
(`with_screen`), read the world. The sample games' `tests/level.rs` show
more.
