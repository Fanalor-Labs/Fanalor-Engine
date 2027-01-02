# Publishing a game on the web

A Fanalor game runs in a browser tab: on WebGPU where the browser has it and
WebGL2 where it does not, with its sprites, 3D meshes, materials, lights,
shadows and skies, glTF models and skinned characters, 2D and 3D physics,
sound in both worlds, networking over WebSockets, keyboard, mouse look,
touch and gamepads. The editor stays native. How it works is in
the decisions starting at ["The engine builds for the web"](decisions/d103-the-engine-builds-for-the-web-every-asset-read.md)
(in order in [ARCHITECTURE.md](ARCHITECTURE.md)'s index).

## Build

Once per machine:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.126 --locked
```

The CLI's version must equal the `wasm-bindgen` crate's in `Cargo.lock`.
`cargo xtask dist --web` checks before it builds and names the version to
install when they differ.

Then, for the build `build.ron` describes:

```sh
cargo xtask dist --web                                    # → dist/<name>-web/
cargo xtask dist --web --manifest platformer.build.ron    # a game with its own code
```

The folder holds four files and needs nothing else:

| File | What it is |
| --- | --- |
| `index.html` | The page: a full-window canvas, a status line, the loader |
| `game.js` | wasm-bindgen's loader |
| `game_bg.wasm` | The player, or the game's own binary |
| `game.pak` | `build.ron` and every asset, fetched once before the game starts |

A scene build ships the player, which starts the scene the manifest names.
A game with its own binary must start through
`fanalor_core::when_assets_ready` — the platformer's `games/platformer/src/main.rs` shows
how — so it runs once the pack has arrived.

## Try it locally

Any static server, from the build folder:

```sh
cd "dist/Fanalor Sandbox-web"
python3 -m http.server 8000      # then open http://localhost:8000
```

Opening `index.html` straight from the disk does not work: a page loaded
from `file://` may not fetch the wasm or the pack.

## Publish

Upload the folder's four files anywhere that serves static files — GitHub
Pages, itch.io (as an HTML game, `index.html` at the zip's root), Netlify,
a bucket behind a CDN. What the server should do:

- **Serve `.wasm` as `application/wasm`.** Every mainstream host does. With
  another type the loader still works, a little slower, and says so in the
  console.
- **Compress.** The wasm is about 23 MB and about 7.0 MB gzipped; hosts
  that gzip or brotli on the fly need nothing more. 3D physics (stage 148,
  `parry3d` and `fanalor-physics3d`) took the player from 18 827 822 to
  19 934 717 bytes (+5.9 %), 5 558 117 to 5 913 739 gzipped (`gzip -9`,
  +6.4 %): `cargo xtask dist --web` for the sandbox build, before and
  after the stage. The rest of 0.5 (3D physics II–IV, 3D animation and
  skinning, 2.5D, 3D audio and networking, stages 149–161) took it to
  22 066 449 bytes, 6 556 065 gzipped (stage 162, +10.7 % and +10.9 %
  since 148). A game with its own code is a little larger: at stage 162
  the courtyard was 22 559 412 bytes (6 681 711 gzipped), the platformer
  22 577 379 (6 673 075) and the arena 22 481 924 (6 659 407); at stage
  172 (0.5.1) the courtyard was 22 622 270 (6 709 795) and the platformer
  22 633 543 (6 695 018); at 0.5.2, with the UI's scaling and 2D's
  touching distance, the courtyard was 22 640 545 (6 716 670, +0.1 %) and
  the platformer 22 658 665 (6 706 593, +0.1 % and +0.2 %); at 0.5.3,
  with the device's recovery and the HUD's size, they held within 0.1 %:
  the courtyard 22 638 699 (6 720 670) and the platformer 22 660 860
  (6 704 968). 0.6 (clip events, 3D IK, ragdolls, picking, world UI;
  stage 186) took the courtyard to 23 420 728 (6 968 282, +3.5 % and
  +3.7 %) and the platformer to 23 422 397 (6 950 195, +3.4 % and
  +3.7 %); the arena was 23 309 836 (6 938 142) and the sandbox player
  22 885 820 (6 831 171), its CI budget's check reading 6 820 428 of
  6 863 507. 0.6.1 was not measured; 0.6.2 (quitting, the options
  screen's language, far sounds' voices, moving vertices) took the
  courtyard to 23 812 575 (7 005 247, +1.7 % and +0.5 % since 186), the
  platformer to 23 851 381 (6 993 485, +1.8 % and +0.6 %) and the sandbox
  player to 23 258 890 (6 860 070, +1.6 % and +0.4 %), its budget's check
  reading 6 849 283 of 6 863 507, 14 224 bytes to spare. 0.6.3 (the
  clipboard, a game's transport, measuring a text, 3D queries by what is
  near) was built with Rust 1.101, which CI had moved to and which makes
  a smaller wasm of the same code, so its sizes do not compare with those
  above: the courtyard 23 472 470 (6 991 195), the platformer 23 500 443
  (6 977 421) and the sandbox player 22 923 743 (6 847 024), its budget's
  check reading 6 834 402, 29 105 bytes to spare. 0.6.4 (hidden text, a
  last frame at the close, eight textures of a material's own, meshes the
  queries build, a client's level synced with its prefabs), with the same
  compiler, took the courtyard to 23 544 801 (7 023 365, +0.3 % and
  +0.5 %), the platformer to 23 584 049 (7 001 508, +0.4 % and +0.3 %) and
  the sandbox player to 23 003 390 (6 871 844, +0.3 % and +0.4 %), its
  budget's check reading 6 858 763, 4 744 bytes to spare (Rust 1.97 makes
  the same sandbox about 6 882 650, over the budget). 0.6.5 (games on
  Android, none of it in a browser's build) left the sandbox player at
  23 003 051 (6 872 168), its budget's check reading 6 858 397, 5 110 bytes
  to spare; the other two were not measured. 0.6.6 (the children lag
  compensation keeps, touch buttons while typing) took the sandbox player
  to 23 047 660 (6 883 455, +0.2 % and +0.2 %), its budget's check reading
  6 870 892 of the 7 213 978 it was raised to. At stage 195 (0.7's ground
  layers, lamp shadows, 3D particles, decals, ambient occlusion and
  quality) the sandbox player is 23 343 529, its budget's check reading
  7 017 744, 196 234 bytes to spare; the courtyard, which uses them all and
  has the options screen now, 24 235 786 (7 257 538), where the sample as it
  was made 23 884 830 (7 174 251) of the same engine, and its `game.pak`
  went from 700 003 to 813 588 bytes. At stage 196, the whole of 0.7, the
  courtyard is 24 248 399 (7 258 720, +3.5 % and +4.2 % since 186), the
  platformer 23 956 463 (7 159 478, +2.3 % and +3.0 %), the arena
  23 790 224 (7 140 938, +2.1 % and +2.9 %) and the sandbox player
  23 342 494 (7 026 472, +2.0 % and +2.9 %), its budget's check reading
  7 015 444, 198 534 bytes to spare. Those are
  `--release` builds; since d154
  `dist` builds with its own profile (fat LTO, one codegen unit), which
  took dodge from 22 177 288 to 18 813 343 bytes (−15.2 %) and 6 566 170
  to 6 084 450 gzipped (−7.3 %), for a link of a couple of minutes per
  game.
- **HTTPS**, or `localhost`: WebGPU is only offered to secure pages. Over
  plain HTTP elsewhere the game falls back to WebGL2.

No special headers are needed: the web build uses no threads, so it does not
need the cross-origin isolation (`COOP`/`COEP`) threaded wasm would.

## What differs from a native build

- **The page sizes the game.** The canvas fills the window; the manifest's
  window size is a desktop setting.
- **Sound starts on the first key, click or touch.** Browsers keep audio off
  until the player interacts with the page; a touch starts it as the
  finger lifts, which is when a browser lets it (stage 171).
- **The keyboard** goes to the canvas from the start; clicking elsewhere on
  the page takes it away, as on any web page.
- **The clipboard is written, not read.** Ctrl+V, Ctrl+C and Ctrl+X (Cmd
  on a Mac) work in a text field: the browser hands the page the text of
  the player's own paste. `tick.clipboard.text()` is always `None`, since
  a page may not read the clipboard by itself, and says so once;
  `set_text` copies over `https` or on `localhost`, shortly after a key or
  a click, and a refusal comes later, in the console. Tested in Chromium:
  nobody has tried it in Safari or Firefox (docs/decisions/d166-a-field-copies-and-pastes-by-the-system-s-keys.md).
- **Mouse look locks the pointer after a click.** A game's
  `tick.window.set_cursor_grab(CursorGrab::Locked)` is the canvas's
  pointer lock, which browsers grant only during a key, click or touch:
  it is asked for at the end of a frame that saw one — not Escape, which
  the HTML spec does not count. The browser lets go on Escape or when the
  page loses the focus; the game reads `cursor_grab()` as `None` while
  still asking, nothing is asked until the next gesture (never in the
  frame the page let go), and the next click locks again. A touch's drag
  reaches the page as raw motion too; it is not counted while a finger is
  down, so a touch stick does not turn a mouse look; a finger's own drag
  is `TouchDrag`, read from the touch events alike natively and here
  (`docs/decisions/170a-touch-zones-in-percent-a-finger-is-its-smallest-zones.md`). There is no `Confined` (the cursor stays free), and
  the motion is the browser's `movementX/Y` in CSS pixels times the
  page's scale — accelerated as the desktop's pointer is
  (`docs/decisions/151-mouse-look-is-a-rate-beside-the-stick-and-a.md`).
- **Saves** go to the browser's `localStorage` for that site, one entry per
  slot — and per file beside them: the rebound controls, and the options
  (display, volumes and HUD size in one `options.settings.ron` key since
  0.6, which reads and then replaces 0.5's second `ui.settings.ron` key).
  Clearing the site's data clears them.
- **The log** goes to the browser's console (F12), and a game that cannot
  start says why on the page.
- **A lost GPU device on WebGPU is made again.** A browser can take the
  device back — Chromium does when its ANGLE GL path cannot share the
  canvas, a driver can reset. The game keeps running unseen while a new
  device, the canvas's surface and every texture, mesh and pipeline are
  made again from the pack; the console has the loss and the recovery
  once each, and the page's status line says "the GPU stopped;
  restarting it" until the new device is in place. A failed try is
  tried again after 1, 2, 4 and 8 s; a device lost again within 10 s of
  each of 3 recoveries in a row, or one whose 5 tries all fail, is left
  lost — ANGLE's GL path loses every device on its first present — and
  the status line then says "the GPU stopped; reload the page". A lost
  WebGL2 context is not handled yet: the page just stops changing
  (docs/decisions/d158-a-lost-device-is-made-again.md,
  docs/decisions/165-a-lost-device-stops-the-drawing.md).
- **No hot reload**, and no files outside the pack.
- **The network is WebSockets only.** A page joins a server by its
  address (`ws://` or `wss://`); it cannot host, and it cannot look for
  games on the LAN — a browser has no UDP, let alone broadcast. The lobby
  screen greys Host and Find on LAN there, and `tick.net.discover` answers
  `DiscoveryError::Unsupported`; the lobby itself works as natively, over
  the WebSocket (docs/guide/08-networking.md). The networked samples join
  from the page's address — `index.html?join=ws://HOST:7778`, and the
  courtyard's `?lobby` for its lobby screen. A game whose `build.ron`
  names its server (`game: (package: "courtyard", server:
  "courtyard-server")`) gets that server from `cargo xtask dist --web`
  too, built natively with the `dist` profile into `dist/<name>-server/`
  beside the web folder with its own copy of the assets: deploy it to a
  machine the players can reach, and the page joins it.
- **3D depth is less precise on WebGL2.** The 3D pass uses reversed Z in a
  32-bit float depth buffer, which natively tells two surfaces 1 cm apart
  at 500 m. On WebGL2 (a browser without WebGPU) the GL backend remaps
  depth to GL's `[-1, 1]` range with no way to turn that off, which costs
  reversed Z its even spread of precision: the error grows with the square
  of the distance over the near plane, about 3 mm at 50 m with the default
  0.1 m `near`, about 30 cm at 500 m. Drawing is still correct — the
  nearer surface wins — only surfaces closer than that flicker against
  each other. A scene with far, close-together surfaces raises its
  `Camera3D`'s `near` (precision scales with it). WebGPU keeps the native
  precision. Pinned in the browser at 1 cm and 50 m by `shapes3d.mjs`.
- **3D's HDR target and MSAA degrade, never fail.** A 3D camera draws
  into `Rgba16Float`, 4× multisampled (`default.render.ron`'s `msaa`). On
  WebGL2 `Rgba16Float` is a render target only with the
  `EXT_color_buffer_float` (or `_half_float`) extension; without it the 3D
  shot draws into the frame's 8-bit sRGB format instead — light past 1
  clips before the tone curve, which still shapes what is under it — and
  where a format cannot be multisampled and resolved it draws one sample.
  Each is said once in the console. wgpu checks WebGL2 textures against
  what the backend reports rather than WebGPU's guarantees, and the
  engine asks the same (`TargetSupport`). Headless Chromium's SwiftShader
  has both: `mixed3d.mjs` draws the same picture on WebGPU and WebGL2.
- **Surface materials light the same on both.** The standard surface
  stays inside WebGL2's budgets, pinned by a test against
  `Limits::downlevel_webgl2_defaults`: 5 sampled textures of 16, and the 3
  of the shadows and the sky, through one sampler, two
  uniform blocks of 144 and 96 bytes, 5 of 15 inter-stage variables, the
  vertex attributes stage 135 pinned. A data texture (normal,
  metallic-roughness, occlusion) is read through a linear view; WebGL2
  cannot view an sRGB texture as linear, so there it is uploaded a second
  time as `Rgba8Unorm` (twice that image's memory) rather than read as
  colour. Alpha to coverage, which smooths a masked material's edge under
  MSAA, is core in WebGL2. `materials3d.mjs` requires the native frame's
  colours to the byte's neighbourhood on WebGPU and WebGL2 — a normal map
  read as sRGB would tilt the whole floor off its colour.
- **A browser starts below a computer's quality** (stage 194): at *medium*
  where the page is pointed at with a mouse, at *low* where with a finger
  (`matchMedia("(pointer: coarse)")`), until the player picks another on the
  options screen. What each draws of the project's `default.render.ron` is in
  `docs/guide/13-3d.md`, "The player's graphics quality".
- **A surface's textures have smaller levels on both** (stage 188), made
  on the CPU before the upload. With no worker threads a picture's are
  made in the frame that decodes it, and one picture is decoded a frame, as
  before. A colour and a data reading of one picture have levels of their
  own, in the two copies WebGL2 already keeps. `anisotropy`
  (`default.render.ron`) needs `EXT_texture_filter_anisotropic` with 16
  offered; a browser without it draws as with 1.
- **Custom surface materials compile for both** (stage 138): the
  composed module goes through naga to WGSL for WebGPU and to GLSL for
  WebGL2; group 1 binds 9 sampled textures (5 standard, 4 custom, each of
  which may hold layers), with group 0's three 12 of the 16 a fragment stage
  has on either backend, and three uniform blocks a fragment stage. WebGL2 refuses a uniform binding
  whose type is not a multiple of 16 bytes
  (`DownlevelFlags::BUFFER_BINDINGS_NOT_16_BYTE_ALIGNED`, checked when the
  pipeline is made), so a custom surface's `struct Material` is aligned
  to 16 — a material of one `vec2` failed there and only there.
  A sprite material's struct is aligned the same way since. What naga
  cannot write as GLSL ES 300 (`textureNumLevels`, `pack4x8unorm`) is
  refused when the material loads, on every platform.
- **WebGPU holds WGSL's uniformity rule; naga does not.** A texture
  sampled inside a branch on a per-pixel value validates natively and
  runs on WebGL2, but Tint refuses the module. A custom surface's module
  and pipelines are made in an error scope — the `GPUDevice`'s own, since
  wgpu 30 panics converting a WebGPU error — and drawn only once it has
  answered; refused, the material draws its standard block and the
  console says why, once. Uncaptured GPU errors are logged, not a panic,
  through `onuncapturederror` on WebGPU.
  Sprite materials take the same scope: refused, their sprites draw
  plainly. `refusals.mjs` pins both on a web-test fixture
  (`web/test/fixtures/`, not a sample), beside a sphere reading four
  textures of its own on both, two of them with layers: a branchy sphere and bar drawn as
  their fallbacks on WebGPU, as written on WebGL2, the plain ones beside
  them drawn on both.
- **Textures with layers** (stage 189) are `TEXTURE_2D_ARRAY` on WebGL2. wgpu's
  GL takes one layer for a plain texture and a square one of a multiple of six
  for cubes, which read black, so the engine gives those counts a layer more.
  `layers3d.mjs` reads back every layer of textures of 1, 2, 5, 6, 7, 8 and 12,
  and the engine's ground of eight, on both.
- `custom3d.mjs` requires the native frame's colours for a data texture
  read unlit and a dissolve's rim on both.
- `lights3d.mjs` requires, on both, three point lights' glows and the
  gradient sky in the native frame's colours: the 6 288-byte light block
  binds within WebGL2's 16 KiB, an instance's flat `Uint32x3` list indexes
  it in GLSL ES 300, and the sky lands at the far plane after GL's clip
  remap.
- **glTF models load from the pack** (stage 143): a model, its `.bin`
  buffers and the images beside it are read through the same funnel as
  every asset — the pack the page fetched — so a model draws on the web
  as natively, with no disk and no network fetch of its own (a URI with a
  scheme is refused on every platform). `models3d.mjs` requires, on both
  backends, `models/pair.gltf`'s textured panel in its PNG's own bytes
  and its tile in its flat colour: an embedded image sampled as linear,
  or a model refused, fails it. The wasm grew with `gltf` and the JPEG
  decoder: `cargo xtask dist --web` of `build.ron` went from 18 827 081
  to 19 816 853 bytes (+967 KiB, +5.3 %), 5 558 474 to 5 845 357 gzipped
  (`gzip -9`, +280 KiB).
- `shadows3d.mjs` requires, on both, the sun's shadows on the ground
  (a floating box's and a grate's bars) and an unshadowed tile in the
  native frame's colours: the shadow map is a `Depth32Float` array of two
  layers at least (GL makes a one-layer texture a plain 2D one), each
  layer drawn as a depth attachment with casters flattened in the vertex
  stage (no unclipped depth on WebGL2), and read through a comparison
  sampler at level 0 — `textureGrad` in GLSL ES 300. `shadow_resolution`
  past the device's limit (2048 is what WebGL2 promises) is drawn at the
  limit, said once.
- `lamps3d.mjs` requires, on both, a torch's and a lamp's shadows in the
  native frame's colours: seven tiles of one more layer of that array
  (never six layers, which GL takes for a cube), each a viewport of its
  depth attachment.
- `occlusion3d.mjs` requires, on both, a board with every texture a lit
  surface may have at once (fourteen of sixteen: four of its own in layers,
  a decal, a lamp's shadow, the occlusion), a room's corner, a box's foot and
  the wall behind a panel darkened as in the native frame, and a soft
  particle's fade at the floor: the scene's depth drawn first into a
  `Depth32Float` texture and sampled by the passes after it, through a
  nearest sampler (a `textureLoad` of it is 0 on WebGL2), the occlusion
  kept in `Rgba8Unorm`. A browser starts at a quality **without** ambient
  occlusion; the fixture's `default.render.ron` asks for it at that one.
- `quality3d.mjs` requires, on both, that page drawn at the quality each
  browser starts at: a computer's at medium — the fixture's darkened corner,
  the lamp's shadow — and a phone's at low, with neither.
- `sky3d.mjs` requires, on both, a panorama sky's ground and the chrome
  sphere's reflection of it in the native frame's colours: the `.hdr`
  read from the asset pack and its harmonics projected on the main
  thread, the specular cube (128² by default on WebGL2, 256² on WebGPU)
  prefiltered by fragment passes from the panorama into a separate cube
  — no compute, and GL samples nothing it draws into — `Rgba16Float`
  where the device can draw it (WebGL2 with `EXT_color_buffer_float`),
  else 8 bits clipped at 1, said once; group 0 holds 13 of WebGL2's 16
  textures with a custom surface's; the light block with the SH and the
  lamps' tiles is 8 480 bytes. A panorama past the device's
  `max_texture_dimension_2d` is halved to fit as it loads.
- **Automatic exposure** (stage 142) meters and adapts by fragment passes
  — a 256² `Rgba16Float` meter reduced by fours to 1 × 1, then two 1 × 1
  targets the adaptation walks between — and the tone curve reads the
  latest with `textureLoad`: no compute, no readback, and nothing sampled
  while drawn into, so WebGL2 runs it as WebGPU does. It needs the float
  3D target: on WebGL2 without `EXT_color_buffer_float` (the 8-bit
  fallback above) an automatic camera is exposed at EV100 15 within its
  range, said once. A manual exposure is a uniform, everywhere.
  `exposure3d.mjs` requires, on both, a uniform floor of linear 0.25
  shown at the metered 0.104 (sRGB 91) rather than EV100 15's 137, on a
  fixture with its own physical-units `default.render.ron`.
- **Skinned meshes** (stage 155) fit WebGL2's limits as they are: a
  skin's joint palette is a 12 288-byte uniform window (256 joints as
  3 × 4 matrices) into one buffer at a dynamic offset in group 2, under
  the 16 KiB block; the skin stream is a third vertex buffer of
  `Uint16x4` joints and `Unorm16x4` weights, 14 attributes of 16 (15
  with the ID pass's id). `skinned3d.mjs` requires, on both,
  `models/walker.gltf`'s leg bent at the knee by its walk — its pixels
  left of the middle and below it, where a leg drawn straight would
  centre — in its unlit colour.
- **2.5D** (stage 157) adds nothing WebGL2 lacks: a `Sprite3D` is
  `builtin:plane` through a generated standard surface, and a render
  texture shown on a surface is one of its five standard images, drawn by
  its camera earlier in the frame and sampled after. `sprites3d.mjs`
  requires, on both, `scenes/sprites3d.ron` as natively drawn: the ring
  cut out of its texture (about 7 300 pixels where a filled quad would
  be 15 000), the 2D camera's red square on the 3D screen, and the HUD
  tag over the coin, each within a few pixels of the native frame's
  place.
- **3D particles** (stage 192b) are simulated on the CPU and drawn through
  one stream of six attributes, 64 bytes an instance, the quad's corners
  made from the vertex's index: no storage buffer, no compute, the same on
  both backends. `particles3d.mjs` requires, on both,
  `scenes/particles3d.ron` as natively drawn: a green ring before a wall,
  none of the cyan one behind it, and two additive rings adding up to
  violet, each within a few pixels of the native frame's place.
- **Decals** (stage 191) are one uniform block of 15 360 bytes, under the
  16 KiB a block may be, and the lit stage's thirteenth texture of sixteen:
  an atlas their pictures are drawn into, a pass a level, each through a view
  of that level alone. `decals3d.mjs` requires, on both,
  `scenes/decals3d.ron` as natively drawn: an area's ring over the floor and
  a step (4 452 pixels round (578, 282)), its inside, and a scorch's black on
  the floor by a crate, each within a few pixels of the native frame's
  place.
- **A UI panel in the 3D world** (stage 179a) adds nothing WebGL2 lacks:
  its UI is drawn with the HUD's pipeline into a render target, then
  straightened by a full-screen pass that reads it with `textureLoad`
  (no sampler, so no filterable-float need), and shown as a `Sprite3D`
  is. `ui_panel3d.mjs` requires, on both, `scenes/ui_panel3d.ron` as
  natively drawn: the panel's red 100 × 50 corner (5 000 pixels round
  (330, 195)) and its green 380 × 40 bar (15 200 round (480, 340)).
  Pressing one (stage 179b) is the frame's pointers met with the panels'
  planes on the CPU, the same on the web; no harness script presses a
  panel yet — `ui_panel3d_input` and the courtyard's `door_panel` run
  natively, headless.
- **A whole 3D game runs on both.** `courtyard.mjs` builds
  `games/courtyard` as `cargo xtask dist --web` ships it and opens it on
  WebGPU and WebGL2: the whole frame — shadows, the HDR sky, the
  billboard, the HUD — and in it the minimap, a top-down `Camera3D`
  drawn into a render texture the HUD shows, where the native frame
  draws it, its ground's flagstones and moss in it. On a touch screen (stage 171) `courtyard-touch.mjs` walks it
  by a thumb on its stick into the first gem and tags by a finger on its
  button, each read back from the game's log.

## Checking a web build

`crates/fanalor-player/web/test/` holds the tests CI runs (Node and
Playwright with a Chromium):

```sh
node crates/fanalor-player/web/test/first-frame.mjs   # the sandbox draws, on WebGPU and WebGL2
node crates/fanalor-player/web/test/play.mjs          # the platformer walks, takes a coin, sounds
node crates/fanalor-player/web/test/device-lost.mjs   # the platformer's device destroyed: no panic, made again, drawn again
node crates/fanalor-player/web/test/shapes3d.mjs      # a 3D scene, and WebGL2's depth at 50 m
node crates/fanalor-player/web/test/mixed3d.mjs       # 3D through AgX, a 2D overlay and the HUD over it
node crates/fanalor-player/web/test/materials3d.mjs   # surface materials lit as natively, on both
node crates/fanalor-player/web/test/custom3d.mjs      # custom surface materials, on both
node crates/fanalor-player/web/test/layers3d.mjs      # textures with layers and the ground, on both
node crates/fanalor-player/web/test/lights3d.mjs      # point lights, the sky and fog, on both
node crates/fanalor-player/web/test/shadows3d.mjs     # cascaded sun shadows and cut-outs, on both
node crates/fanalor-player/web/test/lamps3d.mjs       # a torch's and a lamp's shadows, on both
node crates/fanalor-player/web/test/occlusion3d.mjs   # a room's corners darkened and a soft particle, on both
node crates/fanalor-player/web/test/quality3d.mjs     # the quality a computer's browser and a phone's start at, on both
node crates/fanalor-player/web/test/sky3d.mjs         # an HDR sky drawn and lighting, on both
node crates/fanalor-player/web/test/exposure3d.mjs    # an automatic exposure metered, on both
node crates/fanalor-player/web/test/models3d.mjs      # a glTF model's meshes from the pack, on both
node crates/fanalor-player/web/test/skinned3d.mjs     # a skinned leg bent by its walk, on both
node crates/fanalor-player/web/test/sprites3d.mjs     # sprites, 2D on a 3D screen, a tag, on both
node crates/fanalor-player/web/test/particles3d.mjs   # 3D emitters hidden, shown and added, on both
node crates/fanalor-player/web/test/decals3d.mjs      # a ring, its inside and a scorch on 3D surfaces, on both
node crates/fanalor-player/web/test/ui_panel3d.mjs    # a UI panel in the 3D world, on both
node crates/fanalor-player/web/test/refusals.mjs      # shaders WebGPU refuses draw their fallbacks
node crates/fanalor-player/web/test/pointerlock.mjs   # pointer lock after a click, its release read back
node crates/fanalor-player/web/test/courtyard.mjs     # the 3D sample's frame and minimap, on both
node crates/fanalor-player/web/test/courtyard-touch.mjs  # the 3D sample walked into a gem and tagged by fingers
node crates/fanalor-player/web/test/materials.mjs     # sprite materials compiled by each backend
node crates/fanalor-player/web/test/fullscreen.mjs    # fullscreen from a tick, after a click
node crates/fanalor-player/web/test/rebind.mjs        # rebound controls kept in localStorage
node crates/fanalor-player/web/test/options.mjs       # 0.5's two options keys kept as one, the HUD size with them
node crates/fanalor-player/web/test/clipboard.mjs     # a text field pasted in, copied and cut by the keys
node crates/fanalor-player/web/test/touch.mjs         # the on-screen stick held by a finger
node crates/fanalor-player/web/test/net.mjs           # the browser's WebSocket reaching a native server
node crates/fanalor-player/web/test/arena.mjs         # the arena's web build joining a native server
```

Each builds through `cargo xtask dist --web` into `target/`, serves it and
drives it headless; `--skip-build` reuses the last build.

## The size budget

CI holds the sandbox player's wasm to a size kept in the tree,
`crates/fanalor-player/web/size-budget.txt`: the `release` build of
`build.ron` (the web job sets `FANALOR_DIST_PROFILE=release`), compressed
at gzip's level 9, as a host serving it gzipped sends it. Past it the web
job fails, naming the size, the budget and how far over. Stage 164 set it
at 6 863 507 bytes, 5 % above the 6 536 673 measured then (22 061 677 raw).
0.6 and its patches used that up, 2 581 bytes to spare on `main` after
0.6.5, and 3D lag compensation's kept children (#290) went 6 948 over: it is
7 213 978 since, 5 % above the 6 870 455 measured with them. The check's encoder is `flate2`'s, which comes out 0.2 % under `gzip -9`.
The same check by hand, after a build:

```sh
FANALOR_DIST_PROFILE=release cargo xtask dist --web --out target/web-test
cargo xtask web-size --budget crates/fanalor-player/web/size-budget.txt target/web-test/*-web/game_bg.wasm
```

**Raising it on purpose**: a change that is worth the bytes edits the
number in the budget file, in the same pull request, and says in its
commit what grew and why — the size the job printed, the new budget (the
new size plus 5 % keeps the same room). A growth nobody meant shows up as
the job failing instead. A `dist` build (what `cargo xtask dist` ships)
is smaller than the `release` one the job measures, so it fits whenever
the job passes.
