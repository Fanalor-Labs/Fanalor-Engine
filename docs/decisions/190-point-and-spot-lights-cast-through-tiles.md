# Point and spot lights cast through tiles of one layer (stage 190)

A torch lit through walls until now: of a view's lights only one sun cast
(decision 140). `PointLight3D` and `SpotLight3D` get `shadows:
Option<LightShadows3D>`, none by default, and their maps are **one more layer
of the sun's array**, cut in tiles.

- **A layer, not a texture.** The lit surface holds all 16 textures WebGL2
  gives a stage (d169), so the lamps read the sun's array and comparison
  sampler. The layer is the last, made with the first lamp that casts and
  let go when none has for 120 shots, counted apart from the sun's. A view
  with no lamp casting makes none, uploads the same block but for a zero,
  and draws the same picture to the bit.
  **Never six layers**: `wgpu-hal`'s GLES backend makes a square texture of
  six a cube, as it makes one of one a plain 2D texture. Four cascades and
  the lamps are five; `ShadowLayers::count` is the only thing that says how
  many, a constant assertion holds `MAX_CASCADES + 1 < 6`, and a test walks
  every combination.
- **Sixteen tiles**, four by four: a spot light's cone takes one, a point
  light a cube's six faces. Each looks three texels wider than what it must
  cover, so a point at an edge, moved by its bias, is filtered from the
  tile's own depths and not the neighbour's: no seam. Tiles of one size,
  rather than larger ones for nearer lights (Godot's atlas quadrants,
  Unity's), because a light whose tile changes size changes its shadow's edge
  on screen, and the sizes need a setting nobody has asked for.
  Rejected: a cube map a light (a texture each), dual paraboloids (two tiles
  for six, but they bend straight edges between coarse vertices), and a
  point light as three spots.
- **The choice is by size on screen**: the radius of the ball around what
  the light reaches — a spot's, its cone's — over its distance from the eye.
  In that order each light takes the tiles it needs if they are left, so a
  spot fits where a third point light does not. One chosen last frame counts
  as 1.25 times its size: a still view always chooses the same, a light loses
  its tiles only to one clearly larger, and two of one size do not trade a
  shadow back and forth as the camera sways. What was chosen is kept per eye
  (`LampEyes`), the editor's view and each side world their own, and aged by
  the renderer's frame number: an editor frame prepares the 3D several times.
  Those left
  out light without a shadow and are said once a camera, as a second sun is.
- **A tile is drawn when what it would hold is not in the map.** The pass
  hashes, per tile, every input of its pixels: the matrix it looks through
  and the light's place, and for each caster its mesh's identity on the GPU,
  its sides and winding, its matrix and its palette's bytes; for one cut out
  or that moves its vertices, its material's identity too, its tint and the
  shader it is really drawn with. An opaque one that moves none casts with
  no fragment stage, so a colour or a glow that pulses draws no tile; a
  cut-out's cutoff, and the mipmap levels it reads (188) as they arrive,
  each make another material. Nothing says "this
  changed", so nothing can forget to. A tile whose hash is in a cell of the
  layer is read there; another takes the cell unused the longest. The
  content is the key, so the cells need no owner: two cameras of one world
  share its tiles, a side world drawn between two frames evicts at most what
  it needs, a light that gets its tiles back may find them, and **any of it
  going wrong costs a drawing, never a stale shadow**.
  - *When the inputs are not enough, it is always drawn*: a caster cut out
    or moved by a shader whose own text names `time`, `frame` or
    `light_list`, or that samples a texture a camera draws into
    (`SurfaceMaterial3D::shadow_is_live`). By the words the source uses, so a
    uniform of the game's called `time` costs a tile and a hidden dependency
    cannot be missed by reading the wrong thing. An opaque surface that moves
    no vertex casts its mesh's shape whatever its shader reads.
  - *Cut-outs that are billboards* turn with the camera and are drawn as it
    moves, once for each camera: right, and not free.
  - *A lost device* (d158) makes a new pass with empty cells, and the map
    made again for any reason — another size, a layer more — empties them.
  - Two views that want more than sixteen different tiles between them draw
    the difference every frame: two players in two rooms. It is right and
    costs what drawing them costs; `lamp_shadow_tiles` lowers it.
- **What casts** is what the sun's passes take — `cast_shadows`, never
  blended, in view or not — that is within the light's range and its tile's
  cone, **and that the light lights** (`light_layers`). The sun's casters do
  not ask the last: a sun's layers choose what it tints. A lamp given a
  layer is a lamp of a stage or an inspector's preview, and a mesh it was
  told to leave out should not darken what it lights.
- **Reading it** costs a light without a tile one word and a comparison, and
  only where its light reaches the point at all. With one: a matrix, the
  sun's two biases in the tile's own texels — which widen with distance, so
  they are metres for each metre along the tile's axis — and four taps half a
  texel off, each the sampler's bilinear blend of four comparisons.
  **The normal bias goes by the surface's angle to the tile's axis, not to
  the light.** For the sun the two are one; in a perspective a texel's depths
  lie across the axis, so a wall square to the light at a tile's edge is at
  45° to it and, biased as if the light faced it, speckled there (13 of 255
  on a plain wall; 0 now). The sun
  keeps its nine. The read is at an explicit level, which has no derivative
  and may follow a branch in a loop (`docs/api-notes/wgpu.md`).
  The depth is a perspective's from 5 cm (or a hundredth of a shorter range)
  to the light's range: the light's own torch is not always in the way, and a
  16 m light keeps its precision, as the bias is the texel's.
- **The vertex stage knows which it is** by the frame's `eye.w`: 0 for a
  cascade, which flattens what is before it, 1 for a lamp, whose near plane
  must clip what is behind.
- **The light block** is 8 480 bytes of WebGL2's guaranteed 16 384: the
  tiles' matrices, rectangles and biases and a byte a light.
- **What a frame costs** (`frame/headless/lamps3d-*`: two point lights and
  four spots over two hundred pillars, 640 × 360 on a software rasterizer
  with one thread, the machine busy with other work; the median of eight
  runs, the best in brackets): 46 ms (41) with no lamp casting, 51 ms (46)
  standing still, which is the reads alone, and 80 ms (61) with something
  moving in all sixteen tiles. A GPU was not measured.
- **Its shader names have `3d` in them** (`lamp3d_shadow`, `Lamps3DGpu`,
  `shadow3d_clip`), as the skinning's do (155): a custom surface's own source
  is in their scope, and a game may well have a `cube_face`.
- **The setting** is one number, `lamp_shadow_tiles`, 0 to 16: off and how
  many at once, for stage 194's quality levels.
- **Not yet**: tiles of several sizes; a fade when a light loses or gains
  its tiles (it steps); a bias of its own for each tile's slope; softer or
  sharper filters; cookies; shadows for lights past the 80° a flat tile can
  look from a spot's axis. **Not seen**: a comparison read in a branch inside
  a loop on ANGLE over D3D11, which is WebGL2 on Windows; the web test runs
  it on SwiftShader alone.
