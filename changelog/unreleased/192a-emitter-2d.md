### Changed

- **Breaking, `fanalor-scene`: `ParticleEmitter` is renamed
  `ParticleEmitter2D`** (stage 192a), as its 3D twin comes in this
  release, and with it three types of `fanalor_scene::particles`:
  `EmitShape` is `EmitShape2D`, `Particle` is `Particle2D` and `Particles`
  is `Particles2D`. Rename them in code; there is no alias, and nothing else
  about them changed. Scene files are **version 4**: an older file still
  loads, its `"ParticleEmitter"` read as `"ParticleEmitter2D"`, and the
  editor's next save (or `cargo xtask migrate`) writes version 4. A build
  before this one refuses a version 4 file. A game that names the component
  by a string, in the registry or over the editor's bridge, names it
  `"ParticleEmitter2D"`. Rebuild the game's library with the editor.
