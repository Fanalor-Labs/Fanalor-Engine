# A surface material has eight textures of its own, and one of four binds what it did

**Undone by 189 (0.7)**: a material's own textures are four again, each of
which may hold layers, and the larger group 1 and the `_with_more` are gone.
The count of a stage's textures below still holds.

A game's request: a ground that blends several pictures by maps needs more
textures than the four stage 138 gave a custom surface. The one way around
it was to read the *standard block's* slots as if they were the material's
own: names that lie, and a standard block wearing the wrong pictures
whenever the shader fails. A patch (0.6.4): every change is additive
(decision 173b).

## Why eight, and why no more

wgpu 30's `Limits::defaults()` (WebGPU's guarantee, and what the engine asks
of a native device) and `downlevel_webgl2_defaults()` both give a shader
stage 16 sampled textures and 16 samplers, and its GL backend has exactly 16
texture slots for a whole pipeline (`wgpu-hal` `gles/mod.rs`,
`MAX_TEXTURE_SLOTS`). wgpu counts a pipeline *layout*, by which stages see
each binding, whether the shader reads it or not. So counted:

| Variant | Vertex: textures / samplers / blocks | Fragment: textures / samplers / blocks |
| --- | --- | --- |
| Main pass, four slots | 9 / 1 / 3 | 12 / 3 / 4 |
| **Main pass, eight slots** | 13 / 1 / 3 | **16** / 3 / 4 |
| Shadow and ID passes, four slots | 9 / 1 / 3 | 9 / 1 / 3 |
| Shadow and ID passes, eight slots | 13 / 1 / 3 | 13 / 1 / 3 |

Of the main pass's sixteen, five are the standard block's, eight the
material's, and three the frame's: the shadow map (one depth array for all
the cascades), the sky's cube and the BRDF table. A skinned mesh adds a
uniform block to the vertex stage (4 of 11): its joints are a uniform
buffer, not a texture. `vertex_offset()` (d164) adds nothing: it is why all
of group 1 is counted in the vertex stage too. Lit, unlit, masked and
blended are the same layouts. GL also counts a program's two stages
together: 13 + 16 = 29 of the 32 units GLES 3.0 guarantees.

So eight fits in **every** variant, and a ninth in the main pass in none.
Samplers are not the limit: one serves all of a material's textures.

**What it spends.** The plan kept four of the sixteen free; a material of
eight leaves none. An engine texture still to come in the lit fragment stage
— point-light shadows, a reflection probe, a light's cookie — must share a
texture that is there (an atlas or more layers in the shadow array, the
table folded into another) or be left out for these materials. A material
of four still leaves four.

## Two sizes of group 1

One layout of eight for all would have made every material in every scene
bind, and wgpu track, four more white textures at each change of material;
on WebGL2 that is four more `glBindTexture` and `glBindSampler` calls each.
So group 1 has two sizes (`render3d/surface/slots.rs`, `OwnSlots`): the one
there was, for any material naming four or fewer, and one of eight. The
first twelve bindings are the same in both, so a shader reads its fourth
texture at binding 11 either way; the four more are 12 to 15.

- **Four or fewer costs what it did**: the same layout, the same entries,
  the same pipelines, the same composed text. The layouts, the bind group
  and the pipelines of eight are made with the first material that needs
  them, so a game with none makes none. Such a game pays an enum test per
  material made and per pipeline looked up.
- **The shader says which.** The slots are read off the bindings its
  composed text declares, not off the count handed in, so two shaders of
  one text — one revision, one pipeline — cannot disagree.
- **The stand-in too.** A shader the GPU has not taken yet, or has refused
  (Tint's uniformity rule), draws through the standard's pipeline (138). Its
  material's group is still the larger one, which the standard's usual
  pipeline would refuse, losing the frame: the bank makes the standard once
  more with the larger layout and stands that in.
- **The layout of eight is made where it is needed**, not kept in
  `SurfaceLayouts`: that struct's fields are all public, and a new one is a
  break. wgpu-core keeps one layout for equal entries (its `bgl_pool`) and
  WebGPU calls such layouts equivalent, so a bank's and a material's match.

## The API, additive

`CUSTOM_TEXTURES` stays 4 and `SurfaceTextures::custom` an array of it:
raising the constant would change the type of a public field and of
`SurfaceTextures::views()`, and `custom: [Some(a), None, None, None]` would
stop compiling in a patch. Beside them: `MAX_CUSTOM_TEXTURES` (8),
`SurfaceMaterial3D::with_more` / `is_current_with_more` / `more_views` and
`Renderer::custom_surface_material_with_more`, which take the textures after
the first four as a slice. A game writes none of this — it writes a material
file, whose `textures` was always a map of any length. In 0.7 the array can
become the eight and the `_with_more` go.

The file's format is unchanged. Nine textures is the material's error, with
the reason — "with the standard block's 5 and the 3 of the shadows and the
sky, the 16 a shader may sample in WebGL2 and WebGPU" — and its standard
block is drawn, as any broken material's. The scene's prefetch, the pack,
the file watch, the thumbnails and the live preview walk the material's list
of textures, so they needed no number; the inspector's Add stops at eight.

## Sprite materials

A 2D sprite material has **no** textures of its own (stage 83): it reads its
sprite's `albedo` and its uniforms — one sampled texture and one sampler of
the sixteen. There is no four to raise. If it gains some, its number is its
own: the 2D pass has no shadow map, sky or standard block in its fragment
stage, and a sprite material breaks a batch where a surface breaks a
pipeline, so eight here says nothing about it.

## What the engines do

Godot's spatial shader declares any number of `sampler2D`s and fails on the
device that runs out; Unity's URP
documents 16 samplers a stage and shares them by `SamplerState`; Bevy's
`ExtendedMaterial` adds bindings and leaves the counting to its author. We
say the number and check it at load on every platform, as 138 does with
everything else WebGL2 cannot run: a ground that works on the desktop works
in the browser. Terrains past that use **texture arrays** in Unity and
Godot: below.

## Not yet

- ~~**Texture arrays**~~ (built in 189) (`texture_2d_array`): one of the sixteen for all the
  layers of a ground. A slot's view dimension is part of the layout, so
  group 1 would vary by which slots are arrays, not by a count of two; the
  file needs a new kind of texture (`CustomTextureFile` is an exhaustive
  enum: a break), the layers one size, the inspector a list. A minor's
  work.
- ~~**Mips for surface textures**~~ (built in 188): no texture has a chain (`Texture`,
  `mip_level_count: 1`), so a fine ground shimmers far away whatever the
  number of its textures. It changes every 3D picture there is, so it is a
  minor's too, or a project's setting off by default. What it takes: chains
  averaged in linear light for colour and as written for data; a view of
  level 0 alone for 2D, whose pixel art must not change, since both
  dimensions share a `Texture`; the second, linear copy WebGL2 needs of each
  image given its own; a trilinear sampler, with anisotropy where the
  adapter has it (`DownlevelFlags::ANISOTROPIC_FILTERING`) or a ground at a
  grazing angle only blurs; a cut-out's alpha rescaled per level, or leaves
  thin out with distance; render textures left at one level; a third more
  memory.
- A sampler of a texture's own (clamped, nearest): the material's one
  repeats, linear. Thirteen of the sixteen are free.

## Pinned by

- `surface/limits_tests.rs`: the table above, counted from the entries the
  layouts are made of, against both limits, the main pass at exactly 16; a
  shader reading everything reads 16 in `fs_opaque` and 13 in `vs_main`; and
  every variant — three passes, plain and skinned, opaque, masked, blended —
  made on a device that has **WebGL2's limits and no more**.
- `surface/custom_tests.rs`: nine refused with the reason, one composed by
  hand past the check too; four or fewer keep the old group, five to eight
  take the larger, the binding of each unmoved.
- `surface/bank_tests.rs`: a refused shader of eight draws its standard
  block through the larger group, no GPU error (seen failing with the usual
  stand-in: "BindGroupLayout … is not compatible").
- `headless_surface_eight_textures.rs`: eight flat colours, each read by its
  name to the byte, the eighth as colour and as data, white with no image;
  materials of none, four, five and eight in one frame; a changed eighth
  image makes the material stale. `headless_shadows3d_casters.rs` cuts a
  shadow by the eighth's alpha, `headless_vertex_offset.rs` moves a mesh by
  it, drawn and picked.
- `materials/custom_tests.rs` (assets): eight load, in name order, all told
  to who loads images. `custom3d.rs` (core): the eighth drawn from its file,
  and again when it is repainted on disk. The inspector's own test.
- `refusals.mjs`: in Chromium, on WebGPU and on WebGL2, a lit sphere
  reading all eight, and the shader Tint refuses given eight slots, its
  standard block standing in.
