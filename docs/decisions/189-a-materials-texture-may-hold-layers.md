# A material's texture may hold layers

d169 gave a surface material eight textures of its own, which took all sixteen
a fragment stage has on WebGL2 and WebGPU: nothing was left for what 0.7 adds to
the lit stage (the lamps' shadows, decals, ambient occlusion). A ground is what
wanted eight, and a ground's pictures are alike. So a material's own textures are
four again, and each may be several pictures in layers, read as a
`texture_2d_array`. The user's decision: the eight go, with their second path
through the engine.

## What is in the file

`CustomTextureFile` has a third kind, `Layers(Color, ["a.png", …])` or
`Layers(Data, […])`, beside `Color(path)` and `Data(path)`, which are as they
were: no migration and no format version. Five or more is the material's error,
which names the file, the textures to put together and the guide's section; the
standard block is drawn, as for any broken material. `xtask migrate` cannot do
it, as the shader reads them by name; it names each such material, with the same
words, and `--check` fails on one. Since stage 195 it loads each material as
a game does and names whatever that refuses, a shader that no longer compiles
too: the names 190, 191 and 193 took are met by the same upgrade.

## Which slots are arrays is the layout

A slot's view dimension is part of its bind group layout, so of a pipeline's key.
`OwnSlots` is a mask of four bools, read off the bindings the composed text
declares. All four pictures is the layout there always was, made up front;
another is made with the first material that has it, with the standard's pipeline
over it that stands in for a shader the GPU has not taken. At most sixteen exist
and a scene has one or two; equal layouts made by a bank and by a material are
one to wgpu. Rejected: every slot an array always — a plain picture would be one
too, and GL would need its padding, its own copy beside the 2D view, and every
shader in every game another signature.

## The counts GL takes for something else

wgpu's GL backend chooses what a texture is from its layers: one is a plain
`TEXTURE_2D`, and a square one of a multiple of six a cube or an array of cubes.
Sampled as an array, both read black. Nothing says so. `texture::array`'s
`texture_array` makes a material's arrays and pads those counts by a layer, on
every backend, so a picture of one machine is another's (the shadow map makes its
own and keeps its own guard). The layer more is a
copy of the last, which is what WGSL gives for a number past the last, so a shader
cannot tell. The true count is a constant the composed module declares,
`<name>_layers`, 0 for an empty list; `textureNumLayers` would tell the padded one
and is refused with that name to use.

## Resized, missing, changed

- **Size**: the first file that reads gives it, no more than the device's
  largest. Others are resized on the CPU in the space they are read in, and said
  once a list, with their names and sizes.
- **Missing**: that layer alone is the checker, white for numbers. An empty path
  is white.
- **On GL a picture has two copies** (137), sRGB and linear. Layers are read one
  way, so one is made.
- **A file saved** is written into its layer if its size is the same after the
  resizing; the first file changing size makes them all again off the frame, the
  old drawn until then. Half a saved file is ignored, as for a picture.
- **A lost device**: the store drops them, and the next frame makes them.

## When they are made

The store keeps them by their files and use, shared between materials
(`Textures::layers`). The first frame to draw one makes it there, across the
pool, as it does a picture; a scene loaded over frames makes it ahead, a layer a
unit, so a ground of eight is eight units and not one long one, and no one else
goes on with it in the same frame. Another use of
files there is already one of is made a layer a frame off it, and a mask's cutoff
being dragged waits until it stops, drawn through the nearest meanwhile, as 188
does. Four uses a list at most. A list no loaded material names and nothing drew
for 600 frames is let go: the inspector's, as one is typed.

## The ground

`assets/materials/ground.wgsl`: eight layers by two RGBA pictures of weights, or
four by one, a tiling each, normal maps as a second array. Three textures of the
four. It ships with four 64 × 64 tiles and a 128 × 128 picture of weights, all made
by `crates/fanalor-assets/tests/ground.rs`, in the engine's assets, a new 3D game's
and the courtyard's, held equal by that test. No scene names it: the courtyard's
look is another stage's.

**A layer of no weight is skipped by a branch.** WebGPU lets an implicit
derivative be taken only where every pixel of a group goes the same way; the
gradients are taken first and every layer read with `textureSampleGrad`, which has
no such rule on any backend, and GLSL ES 300 has it as `textureGrad`. Reading each
layer always, its weight zero or not, is the other way:

| Layers there at a pixel, of eight | lavapipe: skipping / reading all | Mesa's GL: skipping / reading all |
| --- | --- | --- |
| 1 | 1.3 / 66.6 ms | 11.3 / 143.2 ms |
| 2 | 18.4 / 69.7 ms | 31.6 / 132.3 ms |
| 4 | 35.7 / 66.9 ms | 65.1 / 125.4 ms |
| 8 | 72.1 / 72.3 ms | 129.2 / 127.0 ms |

What a 960 × 540 picture filled with a ground of colours and normals takes over
one with a plain square, the best of twelve, on a CPU that draws and was not
idle (`headless_ground.rs`, ignored): a fair count of the reads, not a GPU's
time. A ground has one or two layers at most pixels, so the branch is kept; where
all eight are it costs nothing seen.

The weights are read a texel off the picture's edge, since the one sampler repeats
and the far side of a map is not near. Where no weight is, layer 0 shows.

## Rejected

- **An atlas of tiles**: bleeds between tiles at every smaller level.
- **A `.texturearray.ron` asset** (Godot's imported `Texture2DArray`, Unity's
  `Texture2DArray` asset): one more kind of file to make before a material can
  name it, when the list is the material's own.
- **Refusing layers of different sizes** (Unity): a ground that is magenta until
  six files are exported again, for what is one resize at load.
- **Blending by height** in the shipped shader: a fourth number to author per
  layer. A copy of the file may add it.

## Not yet

- A layer as a render texture: a camera draws into a texture of its own.
- A sampler of a texture's own, clamped for the weights (d169).
- Compressed textures, where eight layers of 2048 × 2048 would matter.

## Pinned by

- `headless_surface_layers.rs`: 1, 2, 5, 6, 7, 8 and 12 layers, square and not, as
  colour and as data, each read by number to the byte; also by
  `WGPU_BACKEND=gl`, where it fails with the padding taken out.
- `layers3d.rs` (core) and `layers3d.mjs` (Chromium, WebGPU and WebGL2), one
  fixture: the same counts from files, and the ground's eight layers where their
  weights are 1, each within 2 of 255; a layer repainted, resized, missing and
  mended; a device lost.
- `limits_tests.rs`: a ground of eight layers with a fourth texture and two more
  the frame would bind, 14 in the lit stage, made on a device of WebGL2's limits.
- `headless_ground.rs`: the ground's layers, blends, tilings and normals.
- `texture_layers.rs` (assets): sharing, loading ahead, cutoffs, letting go.
