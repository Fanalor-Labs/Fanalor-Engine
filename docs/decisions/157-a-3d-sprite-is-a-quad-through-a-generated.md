# A 3D sprite is a quad through a generated surface; 2D reaches 3D by render textures and a followed rect (stage 157)

The overview's "2.5D bridges", carried out: a sprite in the 3D world, a
2D scene on a 3D surface, and the HUD kept over a 3D point. Nothing in
the 2D pass changed: `Sprite2D`, its batch, `sort_order` and the painter's
order are untouched, and no 2D type grew a third axis. Each bridge is
built from what 3D already had — the surface material, the render
texture, the camera's projection — so it inherits that piece's shadows,
picking, sorting and web support instead of growing its own.

- **`Sprite3D`** (`fanalor-scene/src/sprite3d.rs`): `texture` or `atlas`
  + `frame`, `color`, `pixel_size` (metres a texel, Godot's 0.01),
  `billboard: None | Full | YAxis`, `alpha: Mask(cutoff) | Blend`
  (`Mask(0.5)` by default), `shaded` (off: drawn in its own colours),
  `double_sided` (on) and `cast_shadows` (on; only a masked sprite casts,
  as a blended surface casts nothing). Every field at its default is not
  written: a plain one is `()`. A 3D component with no 2D field it would
  need to share: `Sprite2D` stays as it is.
- **Drawn as a mesh is** (`draw3d/sprites.rs`, `draw3d/surface.rs`): a
  sprite is a draw-list candidate whose mesh is `builtin:plane` — a 1 m
  square facing +Y — turned a quarter about X to face +Z with its image
  upright and scaled to the frame's texels times `pixel_size`, times the
  entity's scale (`sprite3d/quad.rs`). Its surface is a
  `StandardSurface` generated from a key, `SpriteSurface3D` (texture
  handle, the frame's UV offset and scale, alpha mode, shaded,
  double-sided): `unlit = !shaded`, roughness 1, the atlas frame as the
  material's `uv_transform`. `Draw3D::material` is a `DrawSurface3D {
  Default, Material(handle), Sprite(key) }`, so sprites sharing a key are
  **one instanced draw**, culled, lit, grouped and sorted by the code a
  mesh goes through — a blended sprite is depth-sorted with the blended
  meshes, a masked one drawn with the opaque. In `fanalor-core`,
  `Surfaces` keeps a GPU material per key, made on first use, remade when
  its image changes, and dropped after 600 shots — draws of a 3D
  view, its shadow casters' included — (some seconds) unused. No pipeline, shader or pass was added, and the
  web runs it as it runs any surface.
- **Billboards are placed on the CPU, per view** (`sprite3d/quad.rs`):
  `Full` takes the camera's rotation (the view plane, so a row of sprites
  never fans out at the screen's edge); `YAxis` turns about the world's Y
  toward the camera's back projected on the ground, and looking straight
  down faces against the camera's up, the limit it tips toward. A
  billboard keeps its placement's translation and scale and drops its
  rotation, its parents' included. The shadow pass draws the casters the
  view placed, so a billboard **casts the shadow of what the camera
  sees** — Godot 4's choice (its `MAIN_CAM_INV_VIEW_MATRIX` exists so
  shadow passes billboard toward the main camera), not a second quad
  turned to the light that would cast a shape nobody sees. A masked
  sprite's shadow is cut out by the same cut-out entry a masked material
  uses, and its ID pass is the cut-out ID entry: **it picks by its opaque
  pixels**, a ring's hole selecting what is behind it.
- **Driven as `Sprite2D` is**: `SpriteAnimation` writes a `Sprite3D`'s
  `frame` when the entity has no `Sprite2D`, and the clip properties
  `SpriteColor`/`SpriteFrame` read and write a `Sprite2D`, else a
  `Sprite3D` — no 3D twin of either, as a property names what it moves,
  not the dimension.
- **Refused out loud**: a pixel size that draws nothing, a transform that
  is not finite, each warned and not drawn; a frame past its atlas's last
  drawn as the placeholder, warned. Each is said once per entity and
  reason while it holds (`draw3d/sprite_warnings.rs`): one put right or
  despawned is forgotten, and said again if it breaks again. A sprite
  with no texture is a 1 m white square (`color` tints it); one whose
  image is not loaded yet waits for the frame's resolve.
- **2D on a 3D surface** is stage 84's render texture, now allowed as a
  surface's image (`mesh_instance3d::resolve_world` used to leave the slot
  empty and warn). A `Camera2D` with a `CameraTarget` draws into
  `x.rendertexture.ron`; a surface material naming it as
  `base_color_texture` shows that picture, sampled through its sRGB view —
  one conversion each way, the rule of d003. A `Sprite3D` may name one
  too. **Order**: `shown_by_3d` finds the render textures the 3D world
  may show (sprites' textures, and the images of the surface materials its
  meshes draw with), and `frame_shots_showing` makes every 3D texture shot
  wait for the shots filling those, but its own — stage 136's
  producer-before-consumer order, which so far ordered only 2D consumers.
  The 2D rule stays conservative (a 2D camera may show every render
  texture a world sprite names), so a 2D world sprite showing a 3D
  camera's texture while that camera's surfaces show the 2D one is a
  cycle, drawn with last frame's picture and warned, as before.
- **A camera never draws its own texture**: a 3D camera into a render
  texture leaves out every mesh whose material samples that texture and
  every sprite showing it (`Stores3D::target`, `cull::samples`) — stage
  84's rule for 2D, carried to materials. Sampling a texture while
  drawing into it is a validation error, not a picture. The editor's 3D
  view has no target and shows them all.
- **`UiFollow { target, offset, hide_offscreen }`** (`ui/follow.rs`):
  keeps its entity's `UiRect` over `target`'s origin projected through the
  screen camera of the target's dimension — a `Camera3D` for an entity
  with a `Transform3D`, a `Camera2D` otherwise — within that camera's
  viewport. Which camera is read off the frame's own screen order
  (`camera::screen_shots`, what `frame_shots` lays the screen in: by
  priority, 3D first at a tie, then entity, pruned): of that dimension's
  shots, the one drawing the most of the screen, the later — the one on
  top — at a tie. So a full-screen camera under a picture-in-picture
  inset of higher priority is followed, not the inset (every tag would
  land in it); of two full-screen cameras at one priority, the one the
  frame draws, the higher entity, not the one it prunes; of a split
  screen's equal halves, the one drawn last. Applied
  inside `UiLayout::from_world`: the rect resolves against a zero-size
  parent at the point, so `UiRect::pinned((0, 0), (-50, -20), (100, 20))`
  is a 100 × 20 box standing on it, and layout, clipping, input and the
  HUD's draw need no other change. `offset` is in points, y down; a point
  above the target in the world — a head — is a child entity placed there
  and followed. Taken off the screen, with everything under it, while the
  target is behind the camera, missing, or (with `hide_offscreen`)
  outside the viewport. A scene reference (`SceneRefs`), so a prefab copy
  follows its own target.
- **The projection is public**: `Camera3D::world_to_viewport(placement,
  size, point) -> Option<Vec2>` (`None` behind the camera) and
  `viewport_to_ray(placement, size, at) -> Option<Ray3D>`
  (`camera3d/viewport.rs`), for games — a click into the world, a marker
  at the screen's edge. The editor's `Screen3D` ray now calls the same
  function, so the gizmo, the drop and a game agree to the bit.
- **The editor**: the inspector's `Sprite3D` section edits every field
  (the frame only with an atlas, the shadow only when masked) and
  `UiFollow`'s target, offset and flag; the hierarchy's 3D create menu
  makes a Y-axis sprite; F and the marquee box a sprite as a 1 m stand-in
  (a cube for a billboard, which turns); a click picks it by its pixels.
  The registry registers both with templates; `Sprite3D`'s texture is
  listed among a scene's texture paths, for packing and renames.
- **What the others do**:
  - **Godot `Sprite3D`**: `pixel_size` 0.01, `billboard` Disabled /
    Enabled / Y-Billboard, `alpha_cut` Disabled / Discard / Opaque
    Pre-pass / Alpha Hash, `shaded`, `double_sided`, `transparent`,
    `no_depth_test`, `fixed_size`, `modulate`, flips, offset and axis. A
    `SubViewport` drawn into a `ViewportTexture` on a material is 2D on a
    mesh, and `Camera3D.unproject_position` placing a `Control` is a name
    tag, written by a script.
  - **Unity**: a `SpriteRenderer` is a flat mesh sorted by sorting
    layers, not depth, and billboarding is a script or a
    `BillboardRenderer` (trees) or a particle mode; 2D on a surface is a
    camera's `targetTexture`; a name tag is a world-space `Canvas` or
    `Camera.WorldToScreenPoint` into a screen-space one.
  - **Ours** is Godot's component — its fields, its defaults, its
    billboard modes, its shadow facing the camera — with its alpha modes
    cut to the two our materials already have (Opaque Pre-pass and Alpha
    Hash are Not yet; `transparent` is `Blend`), drawn as Unity draws
    everything, through the material system, so it is sorted by depth
    with the meshes rather than by a layer. 2D on a surface is the one
    render texture both engines use, since stage 84 had it; the name tag
    is a component rather than the script both engines ask for, because
    the HUD is our shared layout and a component is what a scene file and
    the inspector can hold. A world-space canvas was not taken: it would
    be a second UI drawn in the 3D pass, a second layout and input path,
    for what a followed rect and a render texture already cover.
- **No bench**: a sprite costs a mesh candidate (cull, light, group) and
  one key lookup; `draw3d` and `shapes3d/*` already measure that path.

Pinned by `sprite3d/tests.rs` (a full billboard's normal within 0.1° of
the camera's back from 88 eyes round a sphere and upright on screen, a
Y-axis one upright within 0.1° and turned to the camera, the
straight-down limit, 64 × 32 texels at 0.01 drawing 0.64 × 0.32 m and
1.28 × 0.64 under a scale of 2, the component through RON),
`draw3d/sprites_tests.rs` (one instanced draw a surface, sized by its
texels; blended sprites sorted with blended meshes; another mode or an
unloaded image apart; a camera leaving out the sprite and the mesh
material showing its own texture), `draw3d/sprite_warnings.rs` (each
warning said once per entity and reason, forgotten once put right),
`ui/follow/tests.rs` (a rect over a projected 3D point within 1 px of
the projection's own numbers, hidden behind the camera with its child, a
missing target hidden, off screen shown or hidden as asked, the offset
and a split viewport, a 2D target through the 2D camera, the camera the
frame draws on top at a priority tie, a picture-in-picture inset passed
over), `camera3d/viewport.rs` (a ray and a projection round trip),
`camera/frame_texture_tests.rs` (a 3D texture shot after the 2D one its
surfaces show), `animation/tests.rs` (a 3D sprite's frame advanced),
`fanalor-scene/tests/headless_sprite3d_pick.rs` (the ID pass picking a
ring billboard by its band, not its hole or clear corner, from straight
on and from 50° to the side), `fanalor-core/tests/sprites3d.rs` (a
masked ring casting a ring-shaped shadow with a lit hole),
`fanalor-core/tests/surfaces3d_2d.rs` (a 2D scene's red square on a 3D
quad; a 3D texture camera drawn after the 2D camera it shows — it fails
without the order; a camera leaving out the quad and the sprite showing
its texture), `fanalor-core/tests/sprites3d_scene.rs` (the shipped
`scenes/sprites3d.ron`: the ring cut out, the red square on the screen,
the tag 52 px over the coin, the ring's cut-out shadow), and on the web
`sprites3d.mjs` (the same sample on WebGPU and WebGL2).

## Not yet

- Godot's Opaque Pre-pass and Alpha Hash, `no_depth_test`, `fixed_size`,
  flips and an offset from the quad's middle; a sprite's own filter (it
  samples through the surface sampler, linear and repeating, not the
  project's 2D filter, so pixel art is soft up close).
- F and the marquee box a sprite as a 1 m stand-in, not its drawn size.
- A render texture shown on a surface ignores its `nearest`: the
  surface sampler is linear, so a 2D scene on a screen is soft up close.
- Pointer input on a 3D surface's 2D scene (a click on the screen in the
  world reaching the 2D world's UI).
- `UiFollow` through a camera into a render texture, or through a chosen
  camera; its offset is in points only (a world lift is a followed
  child). A missing target hides the rect without a warning.
- Billboarding on the GPU, for very many sprites: each is placed on the
  CPU per view.
