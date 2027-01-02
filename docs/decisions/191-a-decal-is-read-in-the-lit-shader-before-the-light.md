# A decal is read in the lit shader, before the light (stage 191)

Footprints, scorches, posters, and the ring of an area on whatever ground it
falls on. `Decal3D` is a box that lays a picture, a disc or a ring down its
entity's −Y over the surfaces in it.

## Looked at

Godot's `Decal` is a box read in its clustered forward shader from an atlas
of every decal's pictures; its lights and its decals share the cluster.
Unity's URP offers a screen-space pass over the depth buffer, or a buffer
drawn before the lit pass; Unreal draws boxes into its G-buffer, or a
D-buffer under a depth pre-pass. Bevy has the clustered kind, and a mesh
drawn over the depth ("forward decals").

**Godot's, over this engine's lists in place of the cluster.** A pass over the
depth has no normals to fade by nor a way to put its paint under the light
without a second buffer, and must resolve the multisampled target first; a
D-buffer is a depth pre-pass and three targets for every scene. Read in the
surface shader, a decal is paint: the sun, the shadows, the lamps, the sky
and the fog come after it, and MSAA holds.

## Chosen

- **The list a mesh takes is a number in bits it had spare.** A mesh names up
  to sixteen decals. Their indices would be sixteen bytes an instance; but
  meshes standing together take the same ones, so a view keeps the **sets**
  (at most 1 023) as masks of 64 bits in the block, and an instance says which
  is its own in the sixteen bits `Instance3D::lights` left over. **No byte, no
  attribute and no varying is added** to any mesh, and number 0 is none: one
  comparison a pixel where no decal reaches. Past 1 023 sets a mesh gives up
  the decals it would keep last until what is left is a set there is.
- **One uniform block of 15 360 bytes**, under WebGL2's 16 KiB: 64 decals of
  112 and the sets' masks. Bindings 7 and 8 of group 0, the atlas read through
  the sky's sampler: thirteen of the sixteen textures a stage has.
- **Two limits, said once each.** A view lays the **64** of the highest
  `order` and, among equals, those whose boxes stand highest by their distance
  and how far off the middle of the view they are, less their own radius: at
  the edge of the picture one must be nearer to count as much. By the distance
  alone, as it was first, the footprints at a player's own feet pushed the
  ring of its aim, four metres ahead, off the floor (stage 195): what is to be
  over the rest is not what the rest push out. A mesh takes the first
  **sixteen** of them, in that order, that touch its box (the two boxes apart on no axis of either) and share
  a light layer. A list this short does not need the lights' five-term
  measure of importance. They are **painted** by `order`, then by which was
  left last, then by where they stand in the scene: never by the distance, or
  two that overlap would change places as the camera moves.
- **The pictures are copied into one atlas** the first time a view shows one,
  each resized to a square cell of a power of two (32 to 1 024) and given its
  levels there. Every cell stands at a multiple of its own size, so a level's
  texels are the cell's alone, and the read is held half a texel inside it: no
  neighbour bleeds at any level, with no padding to guess. It starts at 1 024²
  and grows to 2 048², WebGL2's guarantee; fuller than that, the cells halve.
  Rejected: a texture array, all of whose pictures are as large as the
  largest, and whose counts of 1 and 6 GL reads as something else (189); a
  texture a decal, of which the stage has three left. A picture still loading
  waits rather than showing the checker; a camera's is copied each frame.
  The copy blends the texels itself, each **premultiplied first**: a sampler
  blends colour and alpha apart, and the clear texels round a white logo, black
  in most files, gave it a grey rim wherever its size was not its cell's. The
  atlas goes, with the pictures it holds, after 600 shots with none.
- **A disc and a ring are formulas**, their edge one pixel wide by the
  derivatives of the surface's own position: sharp from any distance, with no
  picture. **What is smaller than a pixel covers what it is of one**: never
  more than the whole decal's share, and a round one as the box of its area
  from where a pixel is as wide as half of it. Footprints far off fade; before
  that they were dashes, drawn out to whole pixels. A ring of 2 m is the game's first wish, and the default is a disc:
  `()` shows something.
- **It covers the paint**: base colour, metal and glow by its alpha, and adds
  its `emission`. On an unlit surface, which shows its colour as it is and no glow
  of its own, a decal's is added to that colour: an area's ring is as plain
  there as on a lit one. Roughness and normals stay the surface's, so wet stone under
  a footprint is wet.
- **`normal_fade`** is all there up to 60° from the box's top and gone at 90°
  at 1, the default. Godot's default is 0; an area's ring smeared down the
  side of every crate is not what anyone placing one wants first. It fades by
  the mesh's normal, not by the normal map's.
- **It stays in the world, not on the mesh**, as Godot's: a mesh that moves
  through slides under it, and a skinned one is painted where its posed
  surface is. Sticking would be a decal in a mesh's own space, which a
  triangle list and not a box gives; a child of a moving entity does for a
  crate.
- **A custom `surface()` takes them after its own result**, lit or unlit.
  Blended surfaces, sprites, particles and UI panels take none: glass with a
  scorch on the wall behind painted on it again is wrong more often than right.
- **It ages with the game.** `lifetime` and `fade_out` age with the
  simulation, in the step that ages the particles, and a finished one's
  entity goes with its children, as a `one_shot` emitter's does.
- **`tick.decal(decal, at)`** leaves one and answers its entity. The
  project's `decal_limit` (`default.render.ron`, 256; 0 leaves none) counts
  the ones left so and no other: a level's own posters are never what a
  machine gun pushes out. They are entities like any other, so there is no
  second store to save, lose or draw. They have no `SceneId`: not saved, not
  replicated; a networked game sends what happened and each side leaves its
  own.

## Measured

- **A ring of 2 m seen from above is at most 0.4995 of a pixel off its
  circle**, at 0.039, 0.125 and 0.033 m a pixel, and its area within 1 %
  (`headless_decals3d`). At `normal_fade` 1 a decal at a wall's edge has no
  pixel on the face turned away.
- **A decal of 0.32 by 0.64 m covers its area** within 0.9 % as a picture, 1.6 %
  as a disc and 3.1 % as a ring, from 5 mm to 1.4 m a pixel, in the mean of four
  places among the pixels.
- **No decal, no cost**: 176 pictures of the core crate's tests are the same
  to the bit as before this stage. Frames in turns with the last commit's,
  five or six runs each, the median of the medians: the lamps' hall standing
  still +1.2 %, moving +1.6 %, the mixed 2D and 3D frame +0.6 %, the
  courtyard's −0.8 % and its GPU time −0.9 %; the draw list of ten thousand
  meshes −1.2 %.
- **Sixty-four over ten thousand meshes**: 0.28 ms more in the draw list on one
  core (`decals3d/assign`, 1.54 against 1.26). A floor of a hundred tiles and two
  hundred blocks at 640 × 360 on a software rasterizer: 23.1 ms with none,
  30.3 with sixty-four (`frame/headless/decals3d-*`).
- **In the browser**, on WebGPU and WebGL2, `decals3d.mjs` counts 4 456 pixels
  of the sample's ring where the native frame has 4 452, and the middle of each
  mark within a pixel. The player's wasm grows by 31 397 bytes
  gzipped (6 971 271, 242 707 under its budget).

## Not yet

A clip's track on its colour or opacity; roughness and normals of a decal's
own; a fade with the distance; the project's `anisotropy` over the atlas (at
most four reads along the longer side, always); a prefab that is a decal alone
has no thumbnail; a decal's age sent to who joins late. **Not seen**: the
shader on ANGLE over D3D11, which is WebGL2 on Windows; the web test runs on
SwiftShader.
