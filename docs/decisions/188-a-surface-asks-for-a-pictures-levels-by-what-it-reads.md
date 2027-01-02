# A surface asks for a picture's levels by what it reads

Until 0.7 every texture had one level, so a tiled floor shimmered from a few
metres off (137's and d169's Not yet). This stage gives a picture a
surface shows its smaller levels (mipmaps) and the surfaces' sampler an
anisotropy.

## The levels depend on the reader, so the reader asks

A level is an average, and what to average depends on what the numbers are.
`TextureUse` (`fanalor-render`, `texture/usage.rs`) says it:

| Use | Slots | Averaged |
| --- | --- | --- |
| `Color` | the base colour of an opaque surface, the emissive | in linear light; alpha on its own |
| `Translucent` | a blended surface's base colour and own colours | in linear light, weighted by alpha: the black under a leaf's gaps does not stain it |
| `CutOut { least }` | a masked surface's | as `Translucent`, then each level's alpha scaled so as much passes the cutoff as in the picture |
| `Normal` | the normal map | as vectors, each made unit as it is stored |
| `Data` | metallic-roughness, occlusion, a custom `Data` picture | the numbers as they are |

Unity and Godot ask the person: an import setting per texture (sRGB,
normal map, "preserve coverage"). Godot also re-imports a texture with
mipmaps the first time it is used in 3D ("detect 3D"). Ours is that idea
without the import: the material already says what it reads each picture as,
so nothing is set and nothing can be set wrong. A picture no surface names
keeps one level and costs what it did. A custom normal map declared `Data`
is averaged as data: the file does not say that it is one.

**The cutoff** is the one the picture's own alpha is tested against:
`Mask(c)` over `base_color`'s alpha. A mesh's tint multiplies it too and is
not counted; it is the instance's.

**An opaque picture** has one way of being a colour: the three colour uses
come to the same and share their levels.

## Two slots that want different levels of one picture

One picture, one handle, may be a masked leaf here and a blended one there,
or a colour and a height map. Each use gets its own set; neither is drawn
with the other's. The first lies in the picture's own texture, a third more
memory; each other is a texture of its own, level 0 included, as a texture
has one set of levels: 4/3 of the picture each. WebGL2's plain copy of the
picture (137) is there as before, and holds the first data reader's levels.
The alternative — the first asker wins — would make
a material's look depend on what loaded before it.

`Texture::view_for(use)` is what a surface binds. Until a set is made, it is
the nearest there is (another cutoff's), or the picture alone. A surface's
material is remade when the view it wants changes, the rule a reloaded
texture already followed.

## 2D sees none of it

`Texture::view()` and `raw_view()` are views of level 0 alone, whatever
lies under it, and 2D, egui, thumbnails and the UI bind those. A draw never
mixes them with a surface's view of one texture, which on GL would leave one
of the two with the other's levels (docs/api-notes/wgpu.md).

**A `Sprite3D` showing a frame of an atlas** is drawn from the sheet alone
too: its neighbours would be averaged into it. One showing a whole picture
has levels. Render textures stay at one level.

**A sprite's sampler stops at the picture's edges**, where a material's
repeats. Level 0 repeating put half a texel of the opposite edge in a
border; a level as fine as the pixels puts half a pixel there at every
distance, a character's boots as a dash over its head. It is another
sampler in the same binding (`SurfaceLayouts::clamped`), so no pipeline and
no limit changes.

## Made on the CPU, where the picture is decoded

`mip_levels` is a pure function of pixels (`texture/levels.rs`): no device,
any thread, the same on every backend; the GPU has no way to weigh alpha or
count coverage without passes of its own. It reads the picture a row at a
time and keeps a row of each level, so no level is ever held in floats; an
average is never rounded until it is stored. An odd side is averaged three
texels to one, the outer ones in part, so nothing drifts.

- **A scene loaded over frames**: the worker that decodes a picture makes
  the levels its surfaces read (`format::image_uses`,
  `DecodedTexture::decode_for`).
- **A frame that is the first to draw a surface** loads its pictures there,
  as it always has, now across the load pool, four at a time
  (`Textures::load_all_for`). A model's images likewise: one after another
  until now.
- **A picture loaded without them** — 2D had it, or another material reads
  it as something else — is read again on a worker, as the store keeps no
  pixels, and its levels come under its handle, at most one picture a
  frame (`load_for`, `update_levels`). One that had none is made again with
  them inside, the same pixels, so its revision stays and it takes the same
  third more; the first is freed once nothing is bound to it. A model's
  image is taken from the model again, under the caps it was loaded with.
- **The web** has no workers: one picture is decoded, with its levels, a
  frame, as before.
- **A screenshot and a thumbnail** wait for what their own world reads, and
  for no other's (`finish_levels`): what is kept must not depend on what was
  loaded before. So each picture of a dissolve taken this way reads its
  cutoff's set.
- **Pixels provided with no file** (`Textures::provide`) cannot be read
  again: `provide_for` says then and there what reads them.
- **A reload and a new device** (d158) make the sets the texture had.

**A cutoff in motion** — a dissolve, a drag in the inspector — would ask for
another set every frame, each a whole picture read and uploaded. Where
another colour's set can stand in, a cutoff gets its own only once it has
held still for 30 frames; until then the nearest serves, whose coverage is
off far away alone. Coarser steps would still have read at each step. A
picture keeps four sets; past that, one no surface has asked for lately goes,
and while all four are in use no cutoff gets a fifth, so a crowd dissolving
out of step makes no more either. A file that cannot be read again is said
once and drawn without.

## The anisotropy

`default.render.ron`'s `anisotropy`, 1 to 16, 4 by default (Godot's too):
the levels alone blur a floor seen at a low angle. It is one number of the
renderer's, in the one sampler all surfaces share; changing it remakes the
materials. Past either end it is taken as that end and said, not refused.
WebGL2 has it where the driver offers 16, and otherwise draws as with 1.

## Measured

- **Time**: a 2048² picture, one core, release, every byte its own:
  a colour 10 to 15 ms, translucent 12 to 18, a cut-out 24 to 25, a normal
  map 15 to 19, data 10 to 13 (`cargo xtask bench`, `mipmaps/`, on a 2.3 GHz
  Xeon shared with other work).
- **Coverage** of grass and leaves at cutoffs of 0.3, 0.5 and 0.8, every
  level down to 8²: within 0.7 % of the picture's; unscaled, up to 34 % off.
- **The courtyard's first frame** changes in some 150 pixels of 230 400
  against 0.6.6 drawn on the same machine, nearly all on Mira's billboard:
  it has hardly another picture on a surface. The reference it replaces was
  older than 0.6.6: of the 327 pixels between the two, 120 are the door's
  edges and the panel beside it, which it lacked, 147 Mira, and 60 are
  scattered over the frame, at most 8 of 255 off, 0.6.6's as much as ours.
- **A dissolve of 100 frames**, a new cutoff each: no read and no set beyond
  the first, and one of each once it stops.
- **A tiled floor turned by a tenth of a pixel** changes 0.080 of what it
  did at 512 texels a metre, and 0.199 at 128, where most of the picture is
  texels seen larger than pixels, which move as they should.

## Not yet

- Levels for a render texture or a UI panel (179a), which would be made on
  the GPU each time it is drawn.
- Levels for an atlas's frames: each frame would need a border of its own.
- Roughness raised where a normal map's bumps average away (Toksvig, LEAN):
  a bumpy metal far away is a little too shiny.
- A sampler of a texture's own: every material repeats, linear, and every
  sprite is clamped.
- Levels for pixels given to `Textures::provide` without saying what reads
  them: the store would have to keep them.
- Compressed textures (BCn, ASTC), which would take a quarter of the memory.

## Pinned by

- `texture/levels/tests.rs`: a checker is 188 as a colour and 128 as data,
  the coverage above, normals of length 1, odd sides, hidden colour.
- `tests/headless_mipmaps.rs`: the floor, the checker and the anisotropy in
  pixels, each use its own view; `headless_render.rs`: a sprite bit for bit
  the same with and without levels.
- `fanalor-assets/tests/texture_levels.rs`: who gets which levels, asked
  late, refused, reloaded, recreated, let go, a model's; a cutoff in
  motion, a crowd of them, a wait for one's own alone.
- `fanalor-core/tests/surface_levels3d.rs`: the same picture whoever loaded
  the texture first, the sprite beside it unchanged, and the project's
  anisotropy on a floor, a sprite's foot not over its head.
