# 3. A first game

A game's code is a crate in `games/`: a library the editor loads, plays and
reloads while you edit it, and a binary that ships.

<!-- ci -->
```sh
cargo xtask new-game my-game --title "My Game"
cargo test -p my-game
```

`new-game` writes `games/my-game/`: its `Cargo.toml`, `src/lib.rs`, a
`src/main.rs`, a first scene in `assets/scenes/main.ron`, the engine's
starting assets — among them the options and lobby screens
([chapter 5](05-ui.md#an-options-screen),
[chapter 8](08-networking.md#before-the-match-a-lobby)) — a `build.ron`,
and tests: one loads the library as the editor does, one walks the lobby
screen from host to start. Their passing means the game builds and plays.

A name the workspace already uses is refused before anything is written —
a package (`fanalor-platformer`), a library or a binary (`xtask`,
`courtyard-server`), a dependency every game gets (`log`, `serde`) or any
package in `Cargo.lock` (`glam`) — as are the names cargo forbids a binary
(`deps`, `build`, `examples`, `incremental`) and Windows a folder (`con`,
`nul`, `com1`, …): a game of such a name would break or confuse the
workspace's build. The error says what uses it.

## The game

`src/lib.rs` holds one value implementing `fanalor_core::Game`:

```rust
#[derive(Default)]
pub struct MyGame;

impl Game for MyGame {
    fn register(&self, registry: &mut ComponentRegistry) {
        registry.register::<Player>(Player::NAME).with_template();
    }

    fn fixed_update(&mut self, tick: &mut Tick<'_>) {
        let direction = Vec2::new(
            tick.input.action_axis("move_left", "move_right"),
            tick.input.action_axis("move_down", "move_up"),
        );
        for (_, transform) in tick.world.query_mut::<Transform2D>() {
            transform.translation += direction * 3.0 * tick.delta;
        }
    }
}

fanalor_core::export_game!(MyGame);
```

- **`register`** names the game's components, so scenes can hold them and
  the inspector can add and edit them. The name is what a scene file
  stores; write it once, as the type's `NAME` const, so renaming one is a
  single line. A component is any `Serialize +
  Deserialize` struct; state that must survive a reload — a score — lives
  on one.
- **`update`** runs once a frame: read input edges (`pressed()`), update
  text. **`fixed_update`** runs once a physics step: move things, read
  collision events. **`start`** runs once, when play begins.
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
code in mid-play, the scene carried across. A build error is shown in the
Game menu, and the last good code keeps running.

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
`src/main.rs`, options and lobby screens and lobby test — and these differ:

- **`assets/scenes/main.ron`** is 3D: a `Player` walking as a
  `CharacterBody3D` (a capsule collider, and a capsule mesh under it as its
  model) on a floor with a static collider, a `Camera3D` on its shoulder
  through `CameraFollow3D` with the `AudioListener` on it (so 3D sound is
  heard from the camera, chapter 6), a `DirectionalLight3D` casting shadows,
  an `Environment3D` sky, and three `RigidBody3D` crates to push over.
- **`assets/default.input.ron`** adds `look_left`, `look_right`, `look_up`
  and `look_down` on the right stick, and `mouse_look_left`,
  `mouse_look_right`, `mouse_look_up` and `mouse_look_down` on the mouse's
  motion (chapter 5, *Mouse look*); `jump` leaves W and Up to walking
  forward.
- **`src/lib.rs`** walks the character where the camera looks: the move
  actions on the camera's level forward and right, and gravity, through
  `move_and_slide`. The camera turns itself by the stick's look actions,
  which its `CameraFollow3D` names. A click holds and hides the cursor,
  and `pause` (Escape) lets it go; only while it is held does the game
  turn the camera by the mouse's look actions too, so a free cursor
  points at things without turning the view. The game reads the camera's
  turn, and faces the model under the capsule the same way once a frame.
- **`assets/default.render.ron`** turns on `physics_interpolation`, so the
  character and the crates are drawn between their physics steps and the
  following camera does not judder (chapter 4, *Smooth motion*).
- **`editor.ron`**, beside `build.ron`, opens a scene the editor has not
  shown before in the 3D view (`default_view: D3`).
- **`tests/plugin.rs`** turns the camera with the right stick, holds W,
  and checks the character walked within 2° of where the camera looks;
  then checks the mouse turns the camera only while a click holds the
  cursor, and the stick turns it either way.

The walk, from `fixed_update`:

```rust
let (forward, right) = rig_following(tick.world, entity)
    .and_then(|rig| tick.world.get::<CameraFollow3D>(rig))
    .map_or((Vec3::NEG_Z, Vec3::X), CameraFollow3D::flat_basis);
let walk = (forward * stick.y + right * stick.x) * player.speed;
let mut velocity = Vec3::new(walk.x, player.velocity.y, walk.z);
velocity += tick.gravity_3d * tick.delta;
// Kept only from a move that happened.
let Some(slide) = move_and_slide(tick.world, tick.physics_3d, entity, velocity, tick.delta) else {
    continue;
};
if let Some(player) = tick.world.get_mut::<Player>(entity) {
    player.velocity = slide.velocity;
}
```

Only the defaults differ: nothing in the game records which way it was
made. A 3D game can add 2D scenes — a menu, a level of its own — and a 2D
game 3D ones. A 3D game has the 2D game's `sprites/checker.png` too, so
the 2D game's first scene works in it as it is; a 2D game taking the 3D
scene adds the four `look_*` actions to its input map for the camera to
turn. The editor opens a scene with 3D in it in the 3D view, any
other in `editor.ron`'s view (2D without one), and every scene after in
the view it was last shown in. Chapter 13 has the rest of 3D, chapter 4
its physics.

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
`RayHit2D`, `ShapeHit2D`, `Slide2D`, `PoseHistory2D`, `Rewound2D`. The old
names still compile for 0.5, with a warning naming the new one (except
`View2D`'s, which would clash with the scene's `Camera2D`); 0.6 removes
them.

Scene files are version 2: the same file with the components under their
new names. A 0.4 scene, prefab or clip still loads — renamed as it is read,
overrides included — and the editor says in the Console that its next save
writes version 2. To rewrite a whole project at once:

```sh
cargo xtask migrate              # every build.ron's asset root
cargo xtask migrate my/assets    # or a folder
cargo xtask migrate --check      # list what is out of date, change nothing
```

A file is rewritten as an editor save writes it: its leading comments are
kept, any comment inside it is dropped, and `--check` lists a version 2
file written by hand that a save would write differently, too. A
component the engine does not know — a game's own — is written back as it
was. The engine keeps a few 0.4 files among its tests; migrated in a copy,
they come out as version 2 under the new names, and `--check` is then
clean:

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

## Test it

`tests/plugin.rs` plays the scene headless with a key held and checks the
player moved. `fanalor_core::Headless` runs any scene without a window:
step it, press actions, feed it touches and a screen, read the world. The
sample games' `tests/level.rs` show more.
