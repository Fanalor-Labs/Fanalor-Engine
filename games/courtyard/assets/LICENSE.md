# Courtyard's assets

Every asset here is made in this repository and given to the public domain
under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/), except
the font, which is the engine's default font and keeps its own licence.
Nothing is downloaded at build or test time.

The generated files are written by `games/courtyard/tests/assets/` —
`cargo test -p courtyard --test assets -- --ignored` writes them again, and
`the_shipped_assets_are_what_the_generator_writes` (and, for the scene and
the player, `the_shipped_scene_and_player_are_what_the_generator_writes`) fails when a shipped file
is not byte for byte what the generator makes. They are built from
`fanalor-testkit`'s generic pieces: its `GltfBuilder`, and its seeded noise,
sine and WAV writer.

| File | What | Made by | Licence |
| --- | --- | --- | --- |
| `models/level.glb` | ground, walls, the tower and its flights, fountain, TV casing | generator (`level.rs`) | CC0 |
| `models/level.glb.import.ron` | the level's ground drawn by `materials/ground.material.ron` | hand-written | CC0 |
| `models/crate.glb` | a banded wooden crate | generator (`props.rs`) | CC0 |
| `models/door.glb` | a door slab hinged at its origin, with a handle | generator (`props.rs`) | CC0 |
| `models/torch.glb` | an iron bracket, a shaft and a cup of coals | generator (`props.rs`) | CC0 |
| `skies/courtyard.hdr` | a 64×32 equirectangular sky with a sun | generator (`pictures.rs`) | CC0 |
| `sprites/mira.png` | Mira, 16×24 pixel art | generator (`pictures.rs`) | CC0 |
| `textures/footprint.png` | a boot's print, 32×64 | generator (`pictures.rs`) | CC0 |
| `textures/ground/*.png` | flagstones and their normal map, moss, earth, 128×128, and the weights saying where each is | generator (`ground.rs`) | CC0 |
| `models/character.gltf`, `models/character.gltf.import.ron` | the skinned character, 11 joints, `Idle`/`Walk`/`Run` clips (looping) | generator (`character.rs`); no third-party content | CC0 |
| `sounds/footstep.wav` | a 0.2 s footstep | synthesized by the generator (`sounds.rs`) | CC0 |
| `sounds/fountain.wav` | a 2 s seamless fountain loop | synthesized by the generator (`sounds.rs`) | CC0 |
| `scenes/main.ron` | the courtyard scene | generator (`scene.rs`) | CC0 |
| `prefabs/player.prefab.ron` | a player, spawned per peer | generator (`scene.rs`, cut out of the scene) | CC0 |
| `prefabs/lobby.prefab.ron` | the lobby screen | the engine's `assets/prefabs/lobby.prefab.ron`, as arena ships it, laid out for a phone (decision 171) | CC0 |
| `animations/character.animator.ron` | idle / walk / run blend tree | hand-written | CC0 |
| `materials/gem.material.ron`, `materials/tv.material.ron` | gem and TV screen materials | hand-written | CC0 |
| `materials/ground.material.ron` | the ground's three layers | hand-written | CC0 |
| `materials/ground.wgsl` | the shader of a ground of layers | copied from the engine's `assets/` | CC0 |
| `animations/torch.anim.ron` | the torch's flicker | hand-written | CC0 |
| `prefabs/options.prefab.ron` | the options screen | copied from the engine's `assets/` | CC0 |
| `textures/*.rendertexture.ron` | minimap and TV render targets | hand-written | CC0 |
| `default.*.ron` | input, buses, render settings | hand-written | CC0 |
| `fonts/Ubuntu-Light.ttf` | the engine's default font (`DEFAULT_FONT`), as every sample ships it | Dalton Maag, copied from `games/arena/` | Ubuntu Font Licence 1.0, `fonts/UFL.txt` |
