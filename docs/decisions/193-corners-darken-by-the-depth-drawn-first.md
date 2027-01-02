# Corners darken by the depth drawn first (stage 193)

The ambient and the sky lit a corner as brightly as an open wall. With
`ambient_occlusion` on, a 3D view draws its opaque surfaces' depth first,
makes from it how much of that light each point sees, and the lit pass takes
it into the ambient alone. Particles fade by the same depth.

- **The depth is a pass of its own, of one sample, by the surfaces' own
  vertex entries** (d164) — the same skinning, `vertex_offset()` and, for a
  masked one, the same cut: a surface that stood elsewhere in it than on
  screen would wear a halo. The draws are the main pass's opaque ones, in
  its order, through the shadow pass's recorder (`depth_draws.rs`). The main
  pass still clears and fills its own depth: theirs differ in samples, and
  an equal-depth test between two pipelines is one rounding from holes.
  Blended surfaces, sprites and particles are not in it and read no
  occlusion.
- **Read through a nearest sampler.** WebGL2 cannot sample a multisampled
  texture, hence the one sample; there `textureLoad` of a depth is 0 (the
  API notes say why), and `textureSampleLevel` through a `NonFiltering`
  sampler is right on Vulkan, GL, WebGPU and WebGL2. So the depth is not
  written a second time as a colour, which was the plan's other way.
- **Ground truth occlusion at half the size** (Jimenez 2016, what Bevy's
  and Unity's HDRP's are): two planes through the eye, four reads either
  side, turned sixteen ways over each four by four texels; then a mean of
  five texels across and down. Normals come from the depth, by the neighbour
  on whose side the surface runs on, so no second target of normals. The
  blur and the lit pass hold each texel against the plane of the surface it
  is for: one of another surface is not taken, so nothing dark bleeds from a
  box to the wall behind it, and a floor seen along it finds its own.
  - *A wire has no slope*: where the surface runs on to no side, which two
    texels tell and one cannot, it is level with the picture or goes on to
    the nearer neighbour within the radius, as a step's top a row high does
    to its edge. Both are tried and the lighter kept: a guess does not
    darken. By the nearer alone a crown of leaves had black specks, one leaf
    the slope to another; by the sky, a leaf's whose distance squared twice
    is past a float. The sky is no surface, at a far plane or without one.
  - *A pixel no texel round it is on* keeps its light where they are all
    behind it, a cable before a dark wall, and is as dark as those nearer
    where there are any, the wall in a gap between two books.
  - *What is read counts by its height over the surface's plane*, and not by
    the angle it is seen at, as the paper has it: reads are at whole pixels,
    a little off the plane looked along, and a floor seen along it took that
    for a rise, 3.5 % of its light at most. Each texel carries its depth in its other three bytes:
  `Rgba8Unorm`, which every backend draws, and one texture in the lit stage.
  Rejected: Bevy's own, which needs compute and no MSAA; a hemisphere of
  random points, which needs many more reads to be as quiet.
  - *A hair over the plane is level with it*, up to 3 % of its distance and
    whole from 6 % on. A read off the slice may lie behind the point along
    it, where a hair over the plane is straight up and a hair under is
    nothing: on the sign of a depth's last bit hung 3.5 % of a far floor's
    light, on WARP and not on lavapipe. 3 % is ten times what a corner put at
    a 256th of a pixel lifts the nearest read, at any distance; 1 % left the
    boards below darkened where they are two pixels wide.
- **It darkens the ambient and the sky's light**, diffuse and reflected, not
  a sun's, a lamp's nor an emission. **Times the material's own occlusion**:
  a texture holds what its relief hides, finer than a depth of the meshes
  shows, and the two hide different parts of the sky. Unity, Filament and
  Bevy take the lesser of the two, which loses the joints between bricks in
  a corner; what the product costs is that a texture baked with the same
  corner darkens it twice.
- **Off the picture nothing is known.** The nearest pixel of the edge stands
  for what is past it: taking it as
  open left a corner at the edge 16 % darker instead of over 30.
- **Each view has its own**: three textures in its `Targets3D`, of its size,
  let go of when the setting goes off or the view does. The frame's group
  (bindings 10 and 11) is kept by the sky and the view's textures it binds, and let go of with the
  shadow map or the decals' atlas.
  Off, there is no pass and no texture but a white one of one texel; the
  lit shader multiplies by 1.
- **The setting** is the project's, re-read like the others when the file
  changes and handed to the renderer every frame, so a player's options can
  change it between two frames. Its default is the platform's — the first
  that is: on, and off for `wasm32` and Android, where drawing the scene
  twice is dear — said by `cfg!` in one place, as the web's smaller
  `radiance_size` is. (Since
  [194](194-a-lower-quality-is-the-most-a-level-draws.md) it is on everywhere,
  and the level a browser and a phone start at turns it off.) `Renderer`'s own
  default is none: a program that draws by itself asks.
- **Soft particles**: `ParticleEmitter3D::soft`, metres; a particle's
  coverage is its distance to the surface behind it over that, in metres
  along the view, for both blends. It rides in the instance's flags as
  1024ths of a metre, so the instance has not grown. A hard particle reads
  nothing, a soft one before the sky is whole. Without the depth it
  does nothing: a hard edge, as before. `intensity: 0` draws the depth and
  nothing else, for a game that wants one without the other.

## Measured

`headless_occlusion3d`, `headless_occlusion3d_depth`,
`headless_soft_particles3d`, on lavapipe and on llvmpipe's GL, and
`fanalor-core`'s `occlusion3d`:

- A corner lit by the ambient alone, at 1 and 4 samples a pixel, four places
  along the seam: 30 to 35 % darker than the open wall in perspective, 35 to
  43 % in an orthographic view; the open wall is what it is without, to the
  last level.
- A box off the floor, before a wall far behind: the wall round it keeps all
  of its light. Under a sun and a lamp, or an emission: 0 levels apart.
- A floor of six kilometres seen from 1.5 m up, at 1080 rows, turned three
  ways: every pixel keeps all its light, also with seventeen times a depth's
  last bit of noise in what is read, and boards laid 0.01 to 0.3 mm uneven
  (0.965 before). Nearly
  three hundred leaves and twigs one to three pixels wide against the sky,
  and a cable two pixels wide before the corner's seam at eight heights: none
  darkened. A box's top one row high and more keeps its light, and the wall
  in a gap of two or three pixels between boxes 0.66 of it at the most.
- A crown of fifteen hundred leaves a few pixels long, against itself four
  times as large: 0.8 % of its pixels more than a tenth darker than any the
  larger has there. As first built it was 3.5 %.
- Off, and turned off after having been on: the same picture to the bit, no
  pass, no texture.
- A cut-out, a moved surface and a custom cut against meshes of that shape:
  no pixel apart; a skinned mesh, one level.
- A particle's coverage is its distance over `soft` within 0.01; the
  steepest step between two pixels where smoke meets the floor is 1.00 of
  it hard and 0.08 soft.
- **Cost**, `frame/headless/occlusion3d-*`, 640 × 360 at 4 samples, two
  hundred pillars, the best of three runs on lavapipe, with no GPU at hand:

  | | one thread | four threads |
  |---|---|---|
  | off | 42.6 ms | 18.4 ms |
  | the depth alone (`intensity: 0`) | 43.7 ms, +3 % | 18.6 ms, +1 % |
  | on | 64.7 ms, +52 % | 27.9 ms, +51 % |

  A software rasterizer pays for reads a GPU has units for: the share on a
  real one is to be measured there.
- **On by default** on a computer, of the fifteen 3D pictures the samples
  draw — fourteen scenes and the courtyard — nine have any pixel more than
  two levels darker, the most 2.6 % of them in the courtyard's first frame
  (6.1 % after a walk), by 74 levels of 255 at the worst; no pixel of any is
  lighter. With it off the courtyard is its committed reference picture to
  the bit. On, 0.012 % of the picture is past that test's 48 levels, of the
  1 % it allows: the reference was not drawn again.
- **The browser build** is 6 987 970 bytes (`gzip -9`), the decals' and this, and
  has 226 008 left under its budget.

## Not yet

- A depth of the last frame's, or the main pass's own at one sample, in
  place of a second drawing.
- Normal maps do not turn the occlusion; the specular light takes the same
  share as the diffuse.
- A quality: fewer or more reads, full size. At half the size and sixteen
  turns a slanted seam seen along it is faintly beaded, by a few levels, and
  a gap one pixel wide that falls between two texels is not darkened.
