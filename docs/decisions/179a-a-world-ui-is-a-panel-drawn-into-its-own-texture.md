# A world UI is a panel drawn into its own texture (stage 179a)

A sign that reads "Shop" on a wall, a keypad by a door, an inventory on a
workbench, a scoreboard over a court: UI that stands in the 3D world and
is seen from wherever the camera is. 0.5 had two bridges (decision 157):
the HUD placed over a 3D point (`UiFollow`) and a 2D camera's render
texture on a surface. Neither lays a UI out *on* something in the world:
a followed rect is screen-sized whatever the distance, and a render
texture needs a second camera, a file and a material for one label.

This stage draws a panel. Pressing it through the pointer ray (stage
178's) is 179b's.

## Prior art

- **Unreal**: `UWidgetComponent` — a UMG widget drawn into a render
  target of `DrawSize` pixels (redrawn every frame, or at a set rate
  with `bManuallyRedraw`/`RedrawTime`), shown on a quad in `World` space
  (or projected in `Screen` space), one- or two-sided, masked or
  translucent, lit or unlit; its own `WidgetInteractionComponent` traces a
  ray to press it.
- **Unity**: a `Canvas` set to *World Space* — its `RectTransform` in
  world units, scaled down (0.001 a pixel is common), its graphics drawn
  as meshes in the 3D pass straight, without a texture; its
  `GraphicRaycaster` takes the camera's ray. Its layout is the screen
  canvas's.
- **Godot**: a `SubViewport` holding `Control`s, its `ViewportTexture`
  on a `MeshInstance3D`'s material; input is forwarded by a script
  (the "GUI in 3D" demo), `update_mode` `UPDATE_WHEN_VISIBLE`.
- **Bevy**: UI rendered to an `Image` target by a camera, the image on a
  material; picking forwards pointer events through the mesh's UVs.

## Chosen

Unreal's and Godot's shape — the UI drawn into a texture, the texture on
a quad — with the layout being the one the HUD uses, and the texture made
and kept by the engine, drawn again only when what the panel shows
changed. Unity's straight meshes would sort each glyph and rect in the
depth pass, a second way to draw UI; a texture is one quad, drawn as a
`Sprite3D` already is.

- **`UiPanel3D { size: Vec2, pixels_per_metre, double_sided, unlit,
  alpha }`** (`fanalor_scene::ui::panel3d`) on an entity with a
  `Transform3D`: a quad `size` metres across (1 × 0.5 by default, before
  the entity's scale), centred on it and facing its +Z, the UI's top-left
  at the quad's top-left seen from the front. `pixels_per_metre` (400) is
  how many of its UI's points a metre holds. Unlit and blended by default
  (antialiased text); `Mask` cuts it out and casts a shadow, as a masked
  sprite does. Every field `#[serde(default)]`, not written at its default
  (`"UiPanel3D": ()`). A component, so exhaustive (decision 173b).
- **A rect's parent** is its nearest `UiRect` ancestor *below* its nearest
  `UiPanel3D`, else that panel, else the screen (`ui::root::root_of`,
  `UiRoot::{Screen, Panel}`). A panel cuts its UI off from the rect above
  it; the panel's own `UiRect`, if it has one, is no element.
- **Its points are its own**: the panel is `size × pixels_per_metre`
  points across, laid out by `UiLayout::panel(world, panel, points)`; a
  small screen's shrink (decision 155) and the HUD scale a game sets
  (decision 159) are the screen's and leave it alone.
  `UiLayout::from_world` now lays out the screen's elements only, so the
  HUD's hit-test, focus, navigation, batch and overlays — and the editor's
  2D view's UI overlay and click — leave panels out unchanged.
- **One texture a panel**, `Textures::insert_target`: a render target the
  engine makes under a handle (no file behind it), in the renderer's
  format, resized under the same handle (`resize_target`) and made again
  at its size after a lost device. `size × pixels_per_metre` pixels, at
  most **2048** a side (`UiPanel3D::MAX_PIXELS`): past it the whole
  picture is shrunk in step, the layout keeps its points
  (`PanelPicture::scale` pixels a point), and it is said once. A size or
  density with no picture (zero, negative, not finite, under half a pixel)
  is said once and not drawn. A gone panel's texture is kept for the next
  one made — a handle is never freed.
- **Redrawn when its UI changed** (`app/draw/world3d/panels.rs`). Every
  frame, before the shots, each panel's UI is laid out, its texts
  rasterized at its scale (`text::prepare_panels`), batched with the
  HUD's own `ui::mesh::batch`, and hashed (`panel3d::digest`: the
  vertices, indices and runs) together with
  `Textures::revision_of(handle)` of every texture the batch names — a
  count that moves when pixels change under a handle (a reload, the glyph
  atlas growing, a lost device). Drawn again only when that key moved; a
  batch naming a picture drawn every frame (a render texture, a panel's)
  has no key and is drawn every frame. Unreal's `bManuallyRedraw` asks the
  game; a hash asks nobody and costs a layout and a batch, which the HUD
  pays every frame anyway.
- **Drawn straight** (`Renderer::render_ui_texture`): the batch is drawn
  with the HUD's pipeline and blending over a transparent scratch picture,
  which leaves colour multiplied by coverage; a second pass
  (`ui_straight.wgsl`, `textureLoad`s, no sampler) divides it back out
  into the panel's texture. The 3D pass's blended surfaces multiply by
  alpha themselves, so a premultiplied texture would darken every
  antialiased edge twice. Each panel is its own submission: the HUD's
  projection uniform is written once per panel.
- **Uncovered texels dilated**: the same pass gives a texel nothing
  covers the alpha-weighted colour of its covered 3 × 3 neighbours,
  alpha left 0. The texture is filtered linearly; between a covered texel
  and a black transparent one, a magnified edge blended towards black — a
  grey ring round white text. The other way out, a premultiplied texture
  and a premultiplied blend, was rejected: the sprite path, render
  textures and a mask's cutoff all read straight alpha, and a second
  blend mode for one source is a second path through the 3D pass.
- **One scratch, kept**: the premultiplied picture is drawn in the
  top-left corner of one scratch target, grown to the widest and tallest
  panel drawn and scissored to the panel's size, so panels of many sizes
  do not remake it each frame; nothing past a panel's edge is left for
  the dilation to read. It never shrinks (Not yet).
- **A gone panel's texture is parked**: resized to 1 × 1 and kept as a
  spare under its handle, which the next new panel takes and sizes up; a
  spare holds no picture's memory, so they are not capped. A panel's
  warning (shrunk, nothing to draw) is said once per break, as
  `SpriteWarnings`'s are: fixed, then broken again, it is said again.
- **Overlays at the panel's scale**: an open list or a shown tooltip on
  a panel is drawn in its texture, so `text::prepare_panels` rasterizes
  its text at the panel's `PanelPicture::scale` and `prepare` leaves it
  out, as for the elements' own texts.
- **Shown as a `Sprite3D` is** (`draw3d/panels.rs`): `builtin:plane`
  placed by `sprite3d::quad::model`, through the `SpriteSurface3D` its
  texture and modes make, so it is culled, sorted by depth with the
  transparent draws, lit or unlit, shadowed when masked — and picked in
  the editor's ID pass by its quad. `Stores3D::panels` (a
  `PanelPictures3D`) says where each panel's picture is; `None`, the
  default, draws none. Only the list's own world's panels are drawn — not
  a merged side world's (stage 181).
- **The editor**: Create ▸ 3D ▸ *UI Panel*; an inspector section (size,
  pixels a metre, the texture's size and any shrink, alpha, unlit,
  double-sided); a rect under a panel is edited in the hierarchy and
  inspector as any rect, its anchors read against the panel. The 3D view
  shows panels live — drawn before its shots as the game's are; the 2D
  view's UI overlay leaves them out.
- **Shaped for 179b**: `UiRoot` names what an element is laid out on;
  `UiLayout::panel` is the layout a hit through the panel's UVs is tested
  against, in its points, as the screen's is in the HUD's.
- **For 173b's `#[non_exhaustive]` list**: `PanelPicture` (a record
  `UiPanel3D::picture` hands out, read field by field) and `UiRoot` (a
  patch may add a root). `UiPanel3D` is a component and stays
  exhaustive.

Rejected: Unity's straight meshes (a second UI path in the depth pass,
each element sorted); a camera per panel (Godot's `SubViewport` — a
second scene, a file, a material, for a sign); drawing every panel every
frame (Unreal's default: 20 static signs are 20 passes a frame for
nothing).

## Measured

- `headless_ui_panel3d` (scene, GPU): a 1 × 0.5 m panel at 400 px/m is a
  **400 × 200** target; a red 100 × 50-point rect pinned top-left is
  **5000** pixels `[255, 0, 0, 255]` at its corner, every other pixel's
  alpha 0; its quad picked at that corner, nothing 25 px below it.
- `ui_panel3d` (core, GPU, through the engine's frame):
  - square on through an orthographic camera at 400 px a metre, the red
    corner is **100 ± 1 × 50 ± 1** px at the panel's top-left
    (100, 100)–(200, 150) on a 600 × 400 shot;
  - a rect stretched with 10-point margins is **380 × 180** px on a
    600 × 400 shot, on 1200 × 800, and there at a HUD scale of **1.5** —
    while a 100-point HUD square beside it goes 1.5× wider;
  - a still panel is drawn **1** time over **60** frames; its Text
    changed, **2**; its button's face colour changed, **3**;
  - 12.5 m at 400 px/m asks **5000 × 5000**, is drawn **2048 × 2048**,
    said **1** time over 3 frames;
  - from behind, one-sided: **0** pixels differ from the clear;
    double-sided: the red corner mirrored to (400, 100)–(500, 150) ± 1.
- `ui_panel3d_scene` (core, GPU): the shipped `scenes/ui_panel3d.ron`
  on 960 × 540 — the red corner at (280, 170)–(380, 220) ± 1, the
  green bar 380 × 40 at (290, 320), the title's glyphs between them,
  drawn once.
- The web harness (`ui_panel3d.mjs`) draws it on WebGPU and WebGL2: the
  red ~5000 px round (330, 195), the green ~15 200 round (480, 340).
- `headless_ui_texture` (render, GPU): half-alpha white comes out white
  (≥ 254) at alpha 126–129, not grey; opaque red `[255, 0, 0, 255]`;
  an empty pixel far from anything `[0, 0, 0, 0]`; the empty pixel under
  red's edge **`[255, 0, 0, 0]`** (`[0, 0, 0, 0]` without the dilation);
  a green quad overflowing the right edge leaves the last column
  `[0, 0, 0, 0]` at 16 × 32 after a 40 × 20 draw (`[0, 255, 0, 0]`
  without the scissor).
- `ui_panel3d_edges` (core, GPU): a 16 × 8-texel panel at 12.5 screen
  pixels a texel, a white rect on it over a white clear: the darkest
  pixel **≥ 250** (255); without the dilation **225**, a grey ring.
- `panels::tests` (core, GPU): a despawned 400 × 200 panel's texture is
  a spare at **1 × 1** (400 × 200 without the parking), taken by the
  next panel at its 200 × 200; a resize to 800 px/m draws again at
  800 × 400; `forget_drawn` draws again under the same handle; a warning
  said, fixed, broken again is said twice.
- `text::prepare::tests` (scene): an open list on a panel shrunk to
  0.5 px a point rasterizes at **10** px an em, one on the HUD at 1.5 at
  **30**, each only at its own.
- `ui/panels-20`: 20 panels of 24 rects each laid out, batched and
  hashed — what a frame costs before it decides to draw none — **0.59 ms**
  in the bench profile, 30 µs a panel. 1.66 ms first: each panel's batch
  sorted every root's elements before dropping the others', and every
  element's root was found through `hierarchy::ancestors`' gathered
  chain; the batch now skips an element its layout has no rect for, and
  `root_of` walks parents without gathering them.
  `ui/layout/1k-elements` stays 0.12 ms. Each panel still visits every
  `UiRect` of the world (Not yet).

## Not yet

- **Pressing a panel**: hover, press, focus, typing and scroll through
  the pointer ray — stage 179b. In 179a `UiControls` are the screen's;
  a button on a panel wears its face at rest.
- A `UiFollow` under a panel is laid out as a plain rect (it follows
  through the screen's camera, not the panel).
- A panel in a merged side world (stage 181) or a world drawn alone is
  not drawn.
- Mipmaps for a panel seen small and far: it is sampled linearly from
  its one level.
- A panel in screen space at a fixed size (Unreal's `Screen` space):
  `UiFollow` covers a tag.
- A layout of every root in one pass: each panel's visits every `UiRect`
  of the world to find its own, so 20 panels cost 20 passes (0.59 ms for
  480 rects).
- The scratch shrinking: it stays at the widest and tallest panel drawn
  (at most 2048 × 2048, 16 MB) until the device is lost.
- A redraw rate for a panel that changes every frame (Unreal's
  `RedrawTime`); a panel never seen is still laid out and, when changed,
  drawn.
