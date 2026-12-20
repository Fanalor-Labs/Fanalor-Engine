# The 3D sample is generated in-house, and its tick is one function a server can run (stage 160)

`games/courtyard` is 0.5's sample: a walled courtyard walked in the third
person, with crates to push, a hinged door to the garden, four gems to
take, an NPC by the fountain, a minimap, a TV playing a 2D game and the
sounds of the place. It is built from the 3D stages before it and adds
two engine features it needed: a one-shot at an entity's place, for its
footsteps, and `Headless`'s GPU timing, for its benchmark (both below). It is a game crate as `arena` is — a `cdylib` the editor
loads and an `rlib` its binary and, from stage 161, its server link — and
its movement is written for that server from the start.

## The game

- **One function moves the player** (`src/walk.rs`): `walk(world,
  physics, player, steer, gravity, delta)`, arena's `movement::walk`
  shape. Its ground velocity closes on the walk (2 m/s) or run (5 m/s)
  speed at the player's acceleration (14 m/s²), gravity accumulates off
  the floor, and `move_and_slide` (152) carries it. Stage 161 runs it on
  the server and in the client's prediction, so it reads only the world,
  the 3D physics and a `Steer` — the input reduced to a value (a
  direction on the ground in world space and a run flag), which is what
  161 will put on the wire. `Steer::read` turns the stick by the active
  `CameraFollow3D` camera's yaw: forward is away from the camera.
- **The player keeps the ground velocity it asked for**, not what the
  slide left of it. Leaning on the door, the slide's remainder is zero
  every tick, so approaching from it pushed at one tick's acceleration
  and the door opened 3°; keeping the asked velocity pushes at walking
  speed and it opens 72°. The fall is the slide's, so a landing ends it.
- **Crates and the door are bodies the character pushes**
  (`CharacterBody3D::push_force` 400 N): crates are dynamic 20 kg boxes;
  the door is a dynamic 15 kg slab on a hinge `Joint3D` (153) about Y,
  limited to ±100° and closed by a rest spring at 0.15 Hz, so it swings
  open, stays open while leant on and closes behind the player.
- **Gems are sensors** (`Sensor` + a sphere `Collider3D`): a touch is a
  `CollisionEvent3D` with `Touch::Began`, `gems::collect` despawns the gem
  and counts it on the player; a gem named by two events in a frame
  counts once. The HUD's `Gems n / 4` line is rewritten each frame.
- **The character** turns its `Model` child towards its velocity and
  sets the `speed` float of the first `Animator` under it; the animator
  (`animations/character.animator.ron`) is a `Blend1D` tree on `speed`
  with Idle at 0, Walk at 2 and Run at 5 — `models/character.gltf`'s
  `#Animation/Idle`, `/Walk`, `/Run` (154's clips by name).
- **Mira** is a `Sprite3D` (157) — 16 × 24 pixel art, `pixel_size` 0.075,
  billboarded about Y, alpha-masked — with a capsule collider, and her
  name tag a `UiRect` with `UiFollow` on a `Mira Head` child, hidden off
  screen.
- **The minimap** is an orthographic `Camera3D` 40 m up looking down,
  priority −1, drawing into `textures/minimap.rendertexture.ron` (256²);
  the HUD shows it as a 200-point `Sprite2D` in the top-right corner.
  **The TV** is a `Camera2D` at the 2D point (100, 0) drawing a ball and
  two paddles that play themselves (`src/tv.rs`) into a 256 × 144 render
  texture, shown on a plane through an unlit material. Both are 157's
  bridges used as a game uses them; the 2D game lives in the same world
  as the yard, as the overview's "parallel subsystems" have it.
- **Mouse look** is `CameraFollow3D`'s third person on a spring arm (152)
  turned by look actions bound to `MouseMotion` and the right stick
  (151); `src/look.rs` grabs and hides the cursor on a click and lets it
  go on Escape (and the window lets it go on focus loss).
  *Amended by 186:* the mouse is no longer on the look actions; it has
  its own `mouse_look_*`, which `src/look.rs` reads only while the
  cursor is held, so a free cursor can aim at the TV and the door's
  panel.
- **The look**: a directional sun with 2048² cascaded shadows, an HDR
  panorama sky lighting the ambient (`Environment3D` `FromSky`), 4× MSAA,
  pose interpolation on (150).
- **Sounds**: the `AudioListener` is on the third-person camera; the
  fountain is a looping `AudioSource` with a 14 m range; a footstep is
  played at the player's `Feet` with `play_at` (below), as their
  `AudioSource` says — clip, volume, range and bus in the scene,
  `play_on_spawn: false`.
- **A footstep falls due twice a cycle of the clip the blend tree
  plays** (`src/footsteps.rs`): the clips put a footfall at each half,
  so 1.0 m apart at the walk (`Walk`'s 1 s at 2 m/s) and 1.5 m at the run
  (`Run`'s 0.6 s at 5 m/s); between them half of what the synced mix's
  cycle covers, its clips' lengths averaged by the tree's weights; a
  walk's step below the walk, a run's above the run. The speeds are the
  tree's thresholds and the lengths the clips' (`animate::WALK_SPEED`,
  `RUN_SPEED`, `WALK_SECONDS`, `RUN_SECONDS`), checked against the shipped
  animator and model by a test. By distance rather than by the blend's
  phase, so standing and shuffling stay quiet. The speed counted is the
  ground velocity the player keeps — the one its animation shows — so
  leaning on a wall it is drawn walking and its steps go on; counted per
  player, in a registered `Footsteps` component put on each as it walks,
  for stage 161's several players and for d109's hot swap.

## Assets are generated by a committed test

Every asset but the font is made in this repository and is CC0
(`assets/LICENSE.md`). `tests/assets/` writes them —
`cargo test -p courtyard --test assets -- --ignored` — and
`the_shipped_assets_are_what_the_generator_writes` fails when a shipped
file is not byte for byte what it makes, so a hand edit to a generated
file, or a generator change not run, is caught. The level, crate and
door are `.glb`s written with `fanalor_testkit::gltf::GltfBuilder`, the
builder the engine's own glTF fixtures use; the sky is a 64 × 32
Radiance `.hdr` (zenith to horizon gradient, a ground, a sun glow and
disc at the sun light's direction); Mira is a palette PNG. Each is under
96 KiB (checked); together under 100 KiB.

**The scene is generated too** (`tests/assets/scene.rs`), from the same
constants (`layout.rs`) as the meshes: the walls a box collider each
where the wall mesh is, the door's hinge at the doorway's edge, the gems
on the paths. Model mesh colliders are built when a model loads with a
device, so a headless run without one would fall through the floor;
boxes placed in the scene collide everywhere, and a test checks every
solid is a box with room inside it. The scene is saved through
`fanalor_scene::format`, so it is the format the editor writes and opens,
and compared byte for byte as the rest are: its ids are made from each
entity's path of names (a UUID v7 at time zero over a 128-bit FNV-1a of
the path), a model instance's parts `SceneId::derived` from their root as
the engine's spawn makes them, and the links between them carried over
(`tests/assets/scene/ids.rs`), where `SceneId::new` would differ each
run. A scene saved from the editor fails the comparison until the change
goes into the generator.

Why not a downloaded CC0 pack (Kenney): nothing may be fetched at build
or test time, a pack's files would be a licence ledger of their own, and
plain geometry generated from the layout keeps the colliders and the
meshes from drifting apart. The engine's default font is the one
exception: `fonts/Ubuntu-Light.ttf` (Ubuntu Font Licence 1.0, beside it
as `UFL.txt`), which every sample ships as `DEFAULT_FONT`.

## Built on a second branch of this stage

Three pieces of 160 were built in parallel on a second branch and merged
into this one:

- **A positional one-shot**, `TickAudio::play_at(world, entity, clip,
  range, params) -> VoiceId` (`fanalor-core` `app/audio/shots.rs`; guide
  06, "One-shots at an entity"). A tick's one-shots were unpositioned and
  a non-looping `play_on_spawn` source cannot be retriggered, so
  footsteps needed it. A call is heard exactly as an `AudioSource {
  volume: params.volume, range }` on the entity would be — its dimension
  by `heard_in`, through `spatial` or `spatial3d` (158) — and the voice
  follows the entity for the clip's length over its pitch. Each call is
  a voice of its own, so a footstep's tail overlaps the next (`stop` the
  id first to restart instead). An entity despawned mid-sound leaves it
  at its last place; one already dead at the call plays unpositioned,
  said once; a range of zero or less is not positional; a place that is
  not finite is silent, said once; `looping` is turned off, said once (a
  looping sound at an entity is an `AudioSource` on it); a pitch of zero
  or less plays nothing, said once, still issuing an id — its voice would
  hold its first frame for ever and be followed for ever. `fade_out` of
  one follows it to the end of the fade, then forgets it. It takes the
  `&World` so the voice starts at its real gains instead of sliding there
  over the mixer's 15 ms gain smoothing, which would soften a footstep's
  attack. The shape is Unity's `AudioSource.PlayClipAtPoint` lifetime —
  fire and forget, overlapping — with Godot's `AudioStreamPlayer3D`
  placement, following its node: Unity's freezes the sound where it
  started, Godot's restarts on every play. `footsteps::play_footstep`
  calls it with the feet's clip, volume, pitch, range and bus.
- **The skinned character**, `models/character.gltf`: 1.74 m, 11 joints,
  clips `Idle` (2.0 s), `Walk` (1.0 s a stride) and `Run` (0.6 s a
  stride), looping by its import settings (`character.gltf.import.ron`,
  154), generated by `tests/assets/character.rs` (on `fanalor-testkit`'s
  `GltfBuilder`, its `Walk` and `Run` lengths the game's own
  `animate::WALK_SECONDS` and `RUN_SECONDS`) and checked with the other
  generated files, and through the engine's import by
  `tests/assets/character/imports.rs`. It is drawn facing
  +Z, as glTF has it; the scene turns it half a turn inside the player's
  `Model`, so the game turns the model by the world's −Z-forward
  convention.
- **The sounds**, `sounds/footstep.wav` (0.2 s) and `sounds/fountain.wav`
  (a 2.0 s seamless loop), 22 050 Hz mono, synthesized by
  `tests/assets/sounds.rs` from `fanalor_testkit::synth`'s noise, sine
  and WAV writer, checked with the other generated files and decoded
  through `fanalor-audio` by `tests/assets/sounds/decoding.rs`.
- **The game's generators live in the game.** The second branch first
  put the character's and the sounds' generators in `fanalor-testkit`
  and their checks in `fanalor-core`'s and `fanalor-audio`'s tests; they
  moved to `games/courtyard/tests/assets/` with the rest, so an engine
  crate holds nothing of one game. `fanalor-testkit` keeps what any test
  shares: `GltfBuilder` and its primitives (`translation`, `node_count`,
  which the walker uses too) and `synth`'s `Noise`, `sine`, `wav_mono16`
  and `normalized`. The shipped bytes did not change.

## Tests and the benchmark

- **The plugin test** (`tests/plugin.rs`) loads the built library as the
  editor does and plays headless: walking forward 4 s from (0, 0.91, 8)
  reaches z = 0.43, takes the gem in the way and pushes the first crate
  from z = 3.5 to −0.41 (0.02 m sideways), the character's animator told
  2.0 m/s for its blend tree; then, walked into the door
  from 2 m, the door swings 72.6° and the player goes through to the
  garden (z = −14.9).
- **The first frame** (`tests/screenshot.rs`), 640 × 360 with the game,
  is compared with `tests/references/first_frame.png` drawn by lavapipe:
  at most 1 % of pixels may differ by more than 48 in a channel (the
  rule of `fanalor-scene`'s text shots, with a wider share for a lit 3D
  frame); 0 differ on lavapipe. With no adapter it passes saying so, as
  the engine's GPU tests do — which is what CI's workspace tests see, run
  before the driver is installed; a step of its own after the install
  runs it with `FANALOR_REQUIRE_GPU=1`, under which no adapter fails it.
  `FANALOR_BLESS=1` draws it again.
- **The TV** (`tests/tv.rs`): the yard's camera stood 2.4 m before the
  screen, the middle of the picture is the court's green the TV's
  `Camera2D` draws into its render texture (96 % of an 80 × 80 square on
  lavapipe), and moves as the game plays; it draws, so it skips with no
  adapter and runs in CI's lavapipe step beside the first frame.
- **The footsteps** (`tests/footsteps.rs`): played headless into an
  `Audio::feeding` (through `App::with_audio`, added for it), standing a
  second sends no footstep and walking two seconds sends three plays of
  `sounds/footstep.wav`, once each, at the feet's volume or less.
- **The cursor** (`tests/look.rs`): a click through the headless input
  holds and hides it, Escape lets it go and shows it.
- **The web** (`crates/fanalor-player/web/test/courtyard.mjs`, in CI's
  web job): `cargo xtask dist --web` of `games/courtyard/build.ron`
  opened on WebGPU and WebGL2; the minimap — a `Camera3D`'s render
  texture on the HUD — is found where and as large as natively (7 604
  border pixels round (843, 116) on both), with no missing asset.
- **`courtyard_frame`** (`fanalor-bench`, stage 107's harness): a whole
  frame of the game — a tick and a 640 × 360 draw of every camera —
  `courtyard_frame/headless/640x360` on the wall clock and
  `courtyard_frame/gpu/640x360` as the GPU's own time for the frame's
  passes. For the second, `Headless` gained `set_gpu_timing`,
  `gpu_timing_supported` and `gpu_timings`, the renderer's GPU timer
  (timestamp queries) for a run with no window; asked before the first
  screenshot makes the device, the setting waits for it. Both skip with
  no adapter, the second also on an adapter without timestamp queries,
  and a frame that came back untimed fails rather than reading as zero.
  Thresholds 65 %, the other frame benchmarks' noise. CI's bench job
  compares each pull request with its base, so the next change to touch
  the frame is checked against this one. Measured here (release,
  lavapipe on a shared 4-core container, the character in): 34.0 ms and
  35.3 ms on the wall clock in two runs, 40.5 ms and 33.4 ms on the GPU,
  beside `frame/headless/mixed3d-640x360` at 11.3 ms and the 2D sandbox
  at 2.3 ms; lavapipe rasterizes on the CPU, so the two numbers are
  close, where on a real GPU the wall clock is the CPU's recording and
  the GPU time the shaders'. `--compare` of the two runs: no
  regressions. A first run while the machine was busy building read
  108 ms and 98 ms (the sandbox 5.3 ms): the 65 % thresholds are for
  this noise. Only a machine with no adapter (or, for the GPU number,
  no timestamp queries) skips: a scene that will not load or a frame
  that will not draw fails, so a broken asset cannot pass CI as a skip.
  After the review's fixes (footsteps by cadence, the player's state
  saved), `cargo xtask bench --filter courtyard_frame`: 38.2 ms on the
  wall clock and 34.1 ms on the GPU, a second run 32.9 ms and 33.5 ms.
- **A layering exception: `fanalor-bench` depends on a game.**
  `courtyard_frame` lives in `fanalor-bench`, which takes `courtyard`
  as a root workspace dependency (`courtyard = { path =
  "games/courtyard" }`) — the one engine crate that names a game. The
  cost, measured here in release: a bench build compiles the game and
  links its `cdylib` too (cargo builds every crate type of a library a
  binary depends on; a 4.6 MB `.so`), which a rebuild after touching the
  game's code shows as 7.8 s against 6.2 s for touching the bench alone;
  a run of both benchmarks takes 3.2 s, about 19 s over CI's three rounds
  on each side. Moving the benchmark into the game — a binary of the
  game's built on `fanalor-bench` as a library — was weighed and not
  done: CI would still build the game, `cdylib` and all, to run it, so
  nothing is saved; CI's bench job and `cargo xtask bench` would build,
  run and compare two suites a side, the reports of a side merged, with
  the base before the move holding the benchmark in the other suite.
  That is a change to the benchmark harness's shape, larger than the one
  benchmark it moves. When a second game wants a benchmark, a games
  suite beside the engine's is the shape to build, and `courtyard_frame`
  moves into it.

## What the engines do

- **Unity's Starter Assets — Third Person** is the closest shape: a
  `CharacterController` moved by a script reading a small input struct,
  an animator blend tree on a `Speed` parameter (idle, walk, run), a
  Cinemachine third-person follow camera, footsteps played at the foot's
  place (`AudioSource.PlayClipAtPoint`) from animation events. We take
  the struct, the blend tree and the follow camera; footsteps by stride
  rather than by animation event, since the clips' events are not
  imported yet.
- **Godot's third-person shooter demo** downloads large CC-BY assets
  through a separate repository; its scene is authored in the editor.
  A sample here must be small, CC0 and reproducible from the repository,
  so it is generated.
- **Bevy's examples** commit small assets beside the code and draw with
  primitives where they can; the same spirit, carried to generating the
  scene itself.

## Not yet

- **Footsteps from the animation**: by stride, not by the walk clip's
  foot contacts — clip events are not imported from glTF.
- **The TV and the minimap take no input**: pointer input into a UI on a
  3D surface is "Not in 0.5"; the TV plays itself.
- **Model mesh colliders headless**: the level collides by boxes in the
  scene because a model's colliders are built with a device.
- **Networking**: stage 161 (a server running `walk`, the client
  predicting it).
- **One Sprite3D frame**: Mira is one still frame; sprites on different
  atlas frames are separate draws (157), fine for one NPC.
