# Courtyard

A walled courtyard to walk around in the third person: push the crates,
open the hinged door to the garden, climb the tower, take the four gems,
meet Mira by the fountain, watch the TV play a 2D game by itself and tag
the other players — Fanalor's 3D sample. Alone by default, or networked
as `arena` is: a lobby, LAN discovery, a listen or dedicated server, web
clients over WebSocket.

```sh
cargo run -p courtyard                                       # play it (click: mouse look, Esc: let the cursor go, then the options, E: tag; or by touch)
cargo run -p courtyard -- --lobby                            # networked: host, find on the LAN or join by address
cargo run -p courtyard -- --host                             # ... or host at once (UDP 7777, WS 7778, LAN probes 7779)
cargo run -p courtyard -- --join udp://127.0.0.1:7777        # ... and join it
cargo run -p courtyard --bin courtyard-server -- --asset-root games/courtyard/assets  # the dedicated server
cargo test -p courtyard                                      # walk, climb, a networked match, the first frame's picture
cargo test -p courtyard --test assets -- --ignored           # write the generated assets again
cargo test -p courtyard --test shots -- --ignored            # screenshots of a walk, the torch and the marks in target/demo-shots/
FANALOR_BLESS=1 cargo test -p courtyard --test screenshot    # draw the first-frame reference again
cargo build -p fanalor-editor -p courtyard                   # build the editor with it
cargo run -p fanalor-editor -- --game games/courtyard/build.ron scenes/main.ron
cargo xtask dist --manifest games/courtyard/build.ron        # package it, and its server in dist/Courtyard-server
cargo xtask dist --web --manifest games/courtyard/build.ron  # for a browser (index.html?join=ws://HOST:7778)
```

What shows what:

- **The player** is a `CharacterBody3D` moved by `move_and_slide`
  (`src/walk.rs`); its push force shoves the crates (`RigidBody3D`s) and
  swings the door, a hinge `Joint3D` with a limit and a rest spring. The
  camera is `CameraFollow3D`'s third person on a spring arm, turned by the
  mouse while a click holds the cursor (`src/look.rs`; a free cursor aims
  at the TV or the door's panel), the right stick or a finger dragged on
  the right half of a touch screen, and carries the `AudioListener`.
- **On a phone** (`assets/default.input.ron`): a thumb slid in the
  bottom-left corner walks — the further, the faster, a full push runs —
  a finger dragged on the right half looks, and a button low in that
  half (75–95 % across, 55–90 % down) tags without looking. The HUD's
  controls line names the touch screen from the first finger, a pad from
  the next pad button or stick, and the keys again from the next key
  (`src/controls.rs`). The lobby screen (`prefabs/lobby.prefab.ron`) is a
  square that fits a phone held either way, its buttons a finger's size;
  a phone's browser raises no keyboard for its fields, so a phone joins
  with `?join=ws://HOST:7778` and readies up in the room.
- **The character** plays idle, walk and run through a `Blend1D` tree on
  its speed (`animations/character.animator.ron`, `src/animate.rs`).
- **Gems** are sensors: a touch is a `CollisionEvent3D` (`src/gems.rs`).
- **Mira** is a `Sprite3D` billboard; her name tag is a `UiFollow` on the
  HUD.
- **The minimap** is a top-down orthographic `Camera3D` drawing into a
  render texture the HUD shows; **the TV** is a `Camera2D` drawing a 2D
  scene (`src/tv.rs`) into a render texture on a 3D plane.
- **Sounds**: a footstep each time a foot comes down in the walk or run
  the character plays — a footfall event at each foot's mid-stance in
  the `Walk` and `Run` clips (none in the air: off the floor the
  animation stands), kept in
  `models/character.gltf.import.ron`, whose sound the engine plays at the
  foot (no game code) — and the fountain's looping `AudioSource`.
- **Networked** (`src/session.rs`, `src/authority.rs`): the server moves
  every player by its input, steps the crates and the door, and takes the
  gems; a player is spawned per peer from `prefabs/player.prefab.ron`. A
  client predicts its own player through the same `walk` — a replay
  pushes nothing — and draws the rest as the server sends it, its
  crates held kinematic (`src/remote.rs`). Each client is sent what is
  within 14 m of its player in space: the tower's top floor, 16.2 m up, is
  out of reach of the yard below.
- **The tag** (`src/tag.rs`): a ray from the player's eyes at the player
  the camera faces, tested on the server where the shooter saw it (the
  engine's 3D lag compensation); it stuns for 0.75 s, once every 1.5 s.
- **The look**: a directional sun with shadows, an HDR panorama sky lighting
  the ambient, MSAA, ambient occlusion and pose interpolation
  (`default.render.ron`).
- **The ground** is a material of layers, `materials/ground.material.ron`:
  flagstones with a normal map, moss by the walls and for the garden, and
  earth where the way to the tower is worn, each where
  `textures/ground/weights.png` says.
  `models/level.glb.import.ron` puts it on the level's mesh, which is in
  squares of 6 m: a mesh takes 16 decals, and a floor in one piece would
  take 16 footprints in all.
- **The torch** on the east wall has no code: a `PointLight3D` that casts
  shadows, its energy moved by a clip (`animations/torch.anim.ron`), and two
  `ParticleEmitter3D`s, the editor's Fire and Smoke templates made small;
  the smoke fades where it meets the wall, where the ambient occlusion is
  on for it to read the depth of.
- **Each step** (`src/steps.rs`) is the clips' own footfall event, read from
  `tick.clip_events`, with the ground under that foot. It leaves a
  footprint (`src/footprints.rs`), a `Decal3D` by `tick.decal` that lasts
  20 s and fades over the last 8, 60 at once; running, it raises dust, and
  so does a landing (`src/dust.rs`): a burst of the emitter the player's
  prefab carries. The players' own meshes are on a light layer that takes
  no decal. Every screen makes its own; nothing of them is sent.
- **The ring** (`src/aim.rs`) is a `Decal3D` lying where the tag would land:
  round the feet of the player it would stun, or where its ray meets the
  ground within its 10 m. It grows back with the tag.
- **The options** (`src/menu.rs`), the engine's own screen
  (`prefabs/options.prefab.ron`), open by the HUD's button, Escape — when
  no click holds the cursor — or a pad's Start: the graphics' quality, the
  volumes, the keys. The yard goes on under them, and this screen's player
  stands.

Every asset but the font is CC0 and made in this repository:
`tests/assets/` generates the level and its tower, the ground's pictures,
the props, the torch, the sky, Mira, a footprint, the character, the
sounds, the scene and the player prefab, and checks the shipped files are
what it writes, byte for byte (`assets/LICENSE.md`).
