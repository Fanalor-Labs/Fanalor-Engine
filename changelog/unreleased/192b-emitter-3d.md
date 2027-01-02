### Added

- **Particles in the 3D world**: `ParticleEmitter3D` (stage 192b) — fire,
  smoke, dust, sparks. Born at a point or through a sphere, a box, a cone
  or a ring; a direction with a spread, or outward; acceleration and drag;
  the curves, gradients and flipbooks of the 2D emitter; facing the camera,
  upright, flat on the ground or drawn out along the motion; blended by
  alpha or added; lit by the sun and the ambient, or in its own colours;
  `burst(n)`, `emitting` and `one_shot` from game code as in 2D. Each
  emitter is one draw, sorted among the other transparent things, on every
  backend, WebGL2 included. With no texture a particle is a soft round dot;
  one is shown smoothly and with its smaller levels far away, as a
  `Sprite3D`'s is. A fast emitter leaves an even trail, not a clump a frame.
- Editor: **Create ▸ 3D ▸ Particles** makes a Fire, a Smoke, a Dust or a
  Sparks; the 3D emitter's inspector, presets and live preview, and its
  shape and direction drawn in the 3D view.
- `fanalor_render::render3d`: `ParticleDraws3D`, `ParticleDraw3D`,
  `ParticleInstance3D`, `ParticleBlend3D`, and `ParticlePicture3D` with
  `Renderer::particle_picture`, for a program that draws the 3D pass
  itself; `SkyIrradiance::with_directional`.
- The sample scene `scenes/particles3d.ron`.

### Changed

- **Breaking, `fanalor-render`: `Scene3D` has a field `particles`** (stage
  192b): a program that fills one itself gives
  `ParticleDraws3D::NONE`. A game drawn by the engine changes nothing.
- `reset_interpolation` also tells the 3D emitters under an entity that it
  was teleported, so they leave no particles along the jump (stage 192b).
- Editor: the 2D emitter's section in the inspector is headed
  `ParticleEmitter2D`, now that there are two.

### Fixed

- A 2D emitter spawned on the place of a despawned one — the same effect
  shot after shot — no longer replays the last one's particles exactly: its
  seed now counts how often the place was used. The first on each place
  plays as it did (stage 192b).
