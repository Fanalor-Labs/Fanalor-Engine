# A 3D emitter is one instanced draw among the blended (stage 192b)

Fire, smoke, dust and sparks between the meshes, on every backend. 2D has
had emitters since stage 51; 192a took out of them what has no dimension.
This stage adds the 3D one.

## Looked at

Unity's `ParticleSystem` and Godot's `CPUParticles3D` are one component
with a shape, curves over the life and a billboard mode; Godot's
`GPUParticles3D` is a second node with a shader of its own. Unreal's
Niagara and Bevy's Hanabi are graphs over compute. WebGL2, this engine's
floor, has no compute and no storage buffer, so a simulation on the GPU
would be a second one beside the CPU's: **the CPU's alone**, as
`CPUParticles3D`, until a game needs more than 10 000 an emitter.

## Chosen

**`ParticleEmitter3D`** (`fanalor_scene::particles3d`), a component and a
simulation of its own. Its births, its life's curves, its seed, its step's
length and its flipbook are 192a's shared functions; its shapes, its
motion, its facing and its presets are its own. Every field has a default
and the plain ones are not written, so `()` is an emitter.

- **A direction is a vector, and none is outward.** 2D's angle has no such
  value; a `Vec3` of no length has, and it is what a shockwave's ring or a
  cone's sides need: away from the origin through where each is born. The
  spread is even over the cone's solid angle.
- **Motion is exact, not a step's.** The velocity left after drag, how far
  it went and what the acceleration adds to both are the exponential's own
  integrals, so a particle stops and falls at the same place at 10 frames a
  second as at 144. Where the drag over a step is small the formulas divide
  two vanishing numbers, and four terms of their series stand in. A
  `speed_curve` is read halfway through the step.
- **What the rate owes is born through the step**, each at its moment, on
  the line between where the emitter was and is, and as old as the rest of
  the step: an emitter at 30 m/s leaves a trail and not a clump a frame. A
  burst is one moment, the step's end. **A teleport** is told by speed,
  over 500 m/s (nine metres in a frame), as a ragdoll's is over its own; a
  shorter one by `reset_interpolation`, the call a game already makes for
  one, which keeps what is in the air. `restart` forgets everything.
- **An emitter's seed is its entity's place and its generation** (2D's
  too): a shot that took the last one's place in the world does not replay
  its sparks. Generation 0 gives the seed 2D always had.
- **Presets are in the scene crate** (`Preset3D`), not the Create menu's
  alone: a game starts an effect from one too. None names an image.
- **With no texture a particle is a soft round dot**, `(1 − d²)²`, made in
  the fragment shader. An image made once would be one more thing to make
  again after a lost device and would have a size to choose; white squares,
  2D's answer, are no fire.

**Drawn as what it is: instanced quads with a stream of their own.** As
`Sprite3D` was made, each particle could have been a mesh instance: 128
bytes each, a light list, a pass over the culling and grouping. Instead
`ParticleInstance3D` is **64 bytes, six attributes**: the middle, the two
half axes, a colour, a part of the picture and two flags; the corners come
from the vertex's index. The CPU works out the axes, so the shader has one
case for the four facings and a flipbook is four numbers of the instance:
one emitter is one draw, whatever its frames.

**Its picture is a surface's, not a sprite's.** It is read smoothly and
clamped through the surfaces' sampler, whatever filter the project gives 2D,
and shown whole it asks for its levels as `Translucent`, by the same calls
as a `Sprite3D` (188): resolve, scene decode, screenshot. Added light wants
those too, being colour times alpha. A flipbook's sheet keeps one level, its
frames would mix. `ParticlePicture3D` is that bind group, kept by the frame
and remade when the texture or the anisotropy changes.

**Along the motion, what is drawn out is only what the motion adds.** The
dot it is at rest stays turned to the eye, and the stretch lies along the
velocity, where perspective shortens it: rain seen from above closes up to
dots in the middle of the picture instead of vanishing.

**Placed among the blended.** `DrawList3D` holds an emitter's draw apart,
naming which of the blended draws it goes before: its place by the depth
of the middle of its particles' box. A run of blended instances that an
emitter falls inside is split there and nowhere else. `Scene3D::particles`
carries both lists, and the pass records the emitters' while it walks the
blended. Within an emitter that blends by alpha, particles are sorted far
to near by a 64-bit key, depth over index; one that adds is not sorted.

**Two blends, both premultiplied.** Alpha is the surfaces'. Additive adds
the colour and lays its alpha over what is there, the alpha being its
brightest channel: on an opaque picture nothing changes, and on a
transparent one — a 3D view over a 2D one, a render texture — a flame is
kept by the tone pass, which drops what has no alpha. Both sums are the
same in any order. Fog covers an alpha particle as it does a surface, and
only takes from an additive one: the fog's own light is there already.

**`lit` is nine coefficients.** The directional lights and the ambient (or
the sky's) are added into one set of spherical harmonics on the CPU and
read once a corner, with a normal bent outward so the picture is lit as a
ball, not a card. A surface's path — a loop over its lights a pixel, its
shadow cascades — costs most where particles cover each other most. The
cosine of a light held in nine coefficients is within 3 % of the light's
strength everywhere, 6 % over where it faces it.

**World space stays put.** A world-space particle is where it was born,
drawn through no matrix; a merged world's are moved and tinted with it. A
local one is drawn with its entity, sized by its widest axis.

## Rejected

- **A material for particles** (a surface shader of the game's own). A
  second path through the pipeline bank, its 15 pipelines a shader; when a
  game asks.
- **Sorting every particle with every surface**: a draw per particle where
  two emitters meet. Unity and Godot sort by emitter too.
- **Picking a particle in the editor's ID pass**: what is in the air is not
  what is edited. The emitter has an icon, its shape is drawn when it is
  selected.

## Measured

- Ten emitters of 1 000 advanced and written for a view, one core, bench
  profile (`particles3d/*` in `cargo xtask bench`): **0.42 ms** by alpha,
  facing the camera and sorted; **0.37 ms** added and drawn out along the
  motion. (0.70 and 0.51 before with other builds running on the machine.)
- A particle let go at 5 m/s and falling, with a drag of 0 to 10: after a
  second within 0.1 mm of the formula at 10, 30, 60 and 144 frames a second.
- A particle's picture and a `Sprite3D`'s of the same file, 2D's filter
  being `Nearest`: the same within 1/255, eight texels to a pixel and a
  texel to eight pixels.
- On lavapipe (`headless_particles3d`), at 1 and 4 samples a pixel: a wall
  hides the emitter behind it; between two panes one is drawn over the far
  and under the near; forty additive particles in two orders are the same
  within 1/255; an alpha particle in fog is a surface's colour within 1/255.

## Not yet

- ~~**Soft particles**~~ (built in 193): a quad cutting a wall shows a hard
  line unless its emitter is `soft`.
- Simulation on the GPU, meshes as particles, trails, collision, and
  emitters a particle lets go of.
- Lit particles take no shadow, no point or spot light, and every
  directional light whatever its layers; no particle casts a shadow.
- Two emitters one inside the other are drawn one whole after the other.
- An emitter on a body that physics moves goes as its ticks do, and not as
  the body is drawn between them where interpolation is on, as in 2D: on a
  screen faster than the ticks its trail has gaps.
- An emitter drawn alone — a prefab's thumbnail — shows nothing: a side
  world is never ticked.
