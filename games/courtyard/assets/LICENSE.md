# Courtyard's assets

Every asset here is made in this repository and given to the public domain
under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/), except
the font, which is the engine's default font and keeps its own licence.
Nothing is downloaded at build or test time.

Most generated files are written by `games/courtyard/tests/assets/` —
`cargo test -p courtyard --test assets -- --ignored` writes them again, and
`the_shipped_assets_are_what_the_generator_writes` fails when a shipped file
is not byte for byte what the generator makes. The character and the two
sounds come from `fanalor-testkit`'s generators, checked the same way by
`crates/fanalor-core/tests/courtyard_character.rs` and
`crates/fanalor-audio/tests/courtyard_sounds.rs`.

| File | What | Made by | Licence |
| --- | --- | --- | --- |
| `models/level.glb` | ground, walls, fountain, TV casing | generator (`level.rs`) | CC0 |
| `models/crate.glb` | a banded wooden crate | generator (`props.rs`) | CC0 |
| `models/door.glb` | a door slab hinged at its origin, with a handle | generator (`props.rs`) | CC0 |
| `skies/courtyard.hdr` | a 64×32 equirectangular sky with a sun | generator (`pictures.rs`) | CC0 |
| `sprites/mira.png` | Mira, 16×24 pixel art | generator (`pictures.rs`) | CC0 |
| `models/character.gltf`, `models/character.gltf.import.ron` | the skinned character, 11 joints, `Idle`/`Walk`/`Run` clips (looping) | in-house, `fanalor-testkit`'s `GltfBuilder::add_character`; no third-party content | CC0 |
| `sounds/footstep.wav` | a 0.2 s footstep | synthesized in-house, `fanalor_testkit::synth::courtyard::footstep_wav` | CC0 |
| `sounds/fountain.wav` | a 2 s seamless fountain loop | synthesized in-house, `fanalor_testkit::synth::courtyard::fountain_wav` | CC0 |
| `scenes/main.ron` | the courtyard scene | generator (`scene.rs`) | CC0 |
| `animations/character.animator.ron` | idle / walk / run blend tree | hand-written | CC0 |
| `materials/*.material.ron` | gem and TV screen materials | hand-written | CC0 |
| `textures/*.rendertexture.ron` | minimap and TV render targets | hand-written | CC0 |
| `default.*.ron` | input, buses, render settings | hand-written | CC0 |
| `fonts/Ubuntu-Light.ttf` | the engine's default font (`DEFAULT_FONT`), as every sample ships it | Dalton Maag, copied from `games/arena/` | Ubuntu Font Licence 1.0, `fonts/UFL.txt` |
