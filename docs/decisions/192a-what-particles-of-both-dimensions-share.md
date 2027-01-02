# What particles of both dimensions share (stage 192a)

`ParticleEmitter3D` (stage 192b) is a component and a simulation of its
own, with `Vec3`s, simulated on the CPU. Part of what 2D's particles did
held no dimension but was written on the 2D emitter: read from 3D it
would have been copied, or 2D's emitter handed to it. This stage takes
that part out and gives the 2D component its dimension.

## Chosen

**Functions of values, not a trait.** What two emitters share is a few
sums. A trait over "an emitter" would have one implementer today and
would name every field of both; a function that is handed a range and a
curve needs to know neither. So, in `fanalor_scene::particles`:

- `births.rs`: `Births`, the rate's remainder and the bursts waiting, and
  what a step takes of them; `that_fit`, how many there is room for.
- `over_life.rs`: how far through its life a particle is, and its size,
  its curves' factor and its colour there. `look.rs` keeps its public
  functions of a 2D emitter, which now call these.
- `Rng::for_emitter`, an emitter's seed from its entity; `MAX_STEP`, the
  longest step simulated at once, beside `MAX_PARTICLES`.

All four are `pub(crate)`. `Curve`, `Gradient`, `Rng`, `Flipbook` and
`FlipbookTiming` held no dimension already and **stay where they are**, at
the public paths they have: moving them would break a path and give
nothing.

In the inspector the curve, gradient and flipbook editors move out of
`particles/` to sit beside it. The curve's and the gradient's knew no
emitter already (`Line2D`'s width curve is edited by one); the
flipbook's takes the component's name and its `Option<Flipbook>` in place
of the emitter, and the checkbox that turns a curve on goes with the
curve's.

**Left in 2D**, as 192b does not use it: `Simulation`, the GPU's plan, and
the curve tables with their outline row (3D is stepped on the CPU, which
samples the curves themselves); the culling peaks; collisions; the
emission shapes; the presets, written in 2D's directions and units.

## The rename

`ParticleEmitter` is **`ParticleEmitter2D`** (3d-overview "Naming", rule
2), its twin landing in 192b. Scene format **version 4**: a `RENAMES` row
`(3, [("ParticleEmitter", "ParticleEmitter2D")])`, every shipped scene and
prefab written as version 4 by `cargo xtask migrate`, the v3 fixtures kept
with a v4 twin of each, and a v3 emitter pinned loading as
`ParticleEmitter2D`. No Rust alias, as in 176.

By rule 10, three public types that are no component go with it, their
twins being as certain as the component's:

- **`EmitShape2D`** (`EmitShape`): 3D emits from a point, a sphere, a box,
  a cone or a ring.
- **`Particle2D`** (`Particle`): what an emitter's `particles()` gives; a
  3D one has a `Vec3` position and velocity.
- **`Particles2D`** (`Particles`): the emitter's `state`, which is public so
  that `..Default::default()` works outside the crate. The 3D component
  needs the same field for the same reason, holding 3D particles.

None is a key a file stores: a shape is written by its variant's name.

**Kept**: `Flipbook`, `FlipbookTiming`, `Rng`, `MAX_PARTICLES` are shared;
`Simulation`, `ParticleCollision`, `Obstacles` and `GpuPlan` have no twin in
0.7 (simulation on the GPU and collision in 3D are not in it);
`presets::Preset` has none yet: 3D's starting points (fire, smoke, dust,
sparks) may be the Create menu's alone, which 192b decides. `advance`,
`advance_where` and the `particles` module keep their names, as `joint`
does beside `joint3d`.

## Measured

- 18 emitters (three presets by six shapes, half of them colliding, in both
  spaces, a third set to the GPU) stepped 400 times with and without a GPU,
  943 305 particles alive summed over the steps: a hash of every particle's
  bits, quads, tables, bounds and GPU steps is `c17d0bb8f0fbaf53` before
  this stage, after the move and after the rename. Run by hand on Linux and
  not kept as a test: a sine's last bit is the platform's.

## Not yet

- What tells the two emitters apart in the editor's words: the inspector
  still heads the section "Particles" and the menu says "Spawn particles";
  192b names both when there are two.
- **A project on an engine older than its template.** Fanalor Hub writes a
  new project from its own template whatever version is picked (185's Not
  yet), so a 0.7 Hub asked for a 0.6 tag writes a version 4 scene, which 0.6
  refuses; until 0.7.0 is tagged, so does `new-game --standalone` without
  `--engine-path`. The Hub of the version wanted makes a project that opens.
