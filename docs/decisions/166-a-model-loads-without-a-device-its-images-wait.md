# A model loads without a device; its images wait for one (stage 166)

Amends *A glTF file is parsed from bytes, refused whole or stored as parts
under sub-asset paths* (143) and lifts a **Not yet** of *A collider joins
the nearest body above it* (149). Until now a world loaded models only
with a renderer, because a model's images upload to its device. A
model's meshes and materials are CPU data, so a headless server's mesh
colliders waited for a device that never came: a ball dropped on a
`colliders: Mesh` floor fell through it (to y = −17.66 after two
seconds) and the step said "does not collide yet" once per mesh.

- **Images are an optional sink.** `ModelSinks` is the meshes, the
  materials and `images: Option<ImageSink>` — the textures with their
  device and queue. With `None`, `Models::load` and `Models::reload`
  store the triangles and the surface materials as before and leave
  `ModelAsset::images` empty; a model whose file has images is then
  marked waiting (`Models::awaits_images`). A reload with no sink keeps
  the images a previous load uploaded while the file still has images
  (they wait to be replaced), and drops them when it has none.
- **Without a renderer only what collides loads.** Core's
  `World3D::resolve_models` takes the image sink when there is a
  renderer and `None` when there is not; with `None` it walks only the
  paths mesh colliders name, not mesh instances or their materials —
  nothing draws there, so a drawn-only model is not read. The step's
  existing hook (load before the first step that builds a collider)
  runs headless now, as does `Headless::reload` of a model's file.
- **A renderer arriving later uploads only the images.**
  `Models::install_images` runs first in every `resolve_models` that has
  a sink: each waiting model's file is read again and only its images go
  to `Textures`, under the same `#ImageN` paths its materials already
  name, before the surfaces resolve. `Meshes` is untouched, so no mesh
  revision moves and no collider is rebuilt. The file is re-read rather
  than its encoded images kept since the load: a server that never gets
  a device holds none of them. A waiting model remembers how many images
  its materials were made against; a re-read file with another count was
  edited while it waited (with no watcher to reload it), and is installed
  whole — its meshes too, whose revisions then move, as the file's did.
  A file refused at that point warns and keeps its model, its textures
  magenta, until its next reload.
- **A scene change lets go of what no longer collides.** Without a
  renderer, `forget_unused_models` keeps only the models mesh colliders
  name: a server whose next scene only draws a model drops its
  triangles.
- **Who sees it.** A headless session or a dedicated server
  (`fanalor-server`), any world stepped before its renderer exists, and
  `Headless::screenshot`, which makes its renderer on the first shot. `Headless::meshes` and `Headless::models` read what was loaded.

**What the engines do.** Godot's headless export and `--headless` keep
meshes and collision shapes and swap the rendering server for a dummy,
so textures never reach a GPU; Unity's Dedicated Server build can strip
textures while the meshes a `MeshCollider` reads stay; Unreal cooks a
dedicated server without textures and with collision. All three keep the
collision geometry and drop the images. Ours is the same split at
load time rather than cook time — one asset set serves the server and the
client — with the images coming back when a device does.

**Pinned by**:

- `crates/fanalor-core/tests/headless_mesh_colliders/`: a 0.5 m ball
  dropped from 2 m on a `colliders: Mesh` floor rests at y = 0.5 ± 0.02
  after 120 frames with no "does not collide" line, and at −0.5 ± 0.02
  once the floor's file is saved a metre lower and reloaded headless; a
  drawn model and a mesh collider's model load 1 model headless, its
  image waiting; a renderer arriving later draws the collider's textured
  quad (9 × 9 centre pixels the image's colour ±2, none magenta) with
  its mesh revision unchanged (GPU; skipped without an adapter unless
  `FANALOR_REQUIRE_GPU=1`).
- `crates/fanalor-core/tests/physics3d.rs`: 149's convex crate lands at
  0.5 ± 0.02 headless, with no adapter asked for.
- `crates/fanalor-assets/tests/models_without_device.rs`: a load and a
  reload with no device, then `install_images` once, leaving the mesh
  revision as the reload left it; a no-device reload of a file that lost
  its image holds no image handle; a file given a second image while it
  waited is installed whole (2 images, a new mesh revision).
- `world3d/models/tests.rs` (core): with no renderer, a model scene 1
  collides with and scene 2 only draws is let go of, and not read again.

## Not yet

- **Loading off the frame thread**: as at 143, a model's first read
  hitches its frame, and `install_images` reads the file a second time.
- **A preview of a waiting model**: the editor's asset thumbnails share
  the scene's `Models`; the editor has a renderer before any scene model
  loads, so none waits there today.
- **A server still copies embedded images**: `fanalor-gltf`'s parse
  copies each embedded image out of its buffer and charges it to
  `Limits::image_bytes` before the install drops it, so a heavily
  textured model can be refused on a server for images it never uses.
- **A refused `install_images` waits for an edit**: a file that will not
  read when the device arrives keeps its textures magenta until the file
  changes and reloads it; nothing retries on its own.
- **An edit that keeps the image count**: the count is the only sign a
  waiting file changed, so an edit made while it waited, with no
  watcher, that keeps as many images mixes the new file's images with
  the old one's meshes until the file is reloaded.
- **The courtyard's level** still collides by boxes (decision 160); its
  models' mesh colliders are 0.6 (0.5.1's spec, Non-goals).
