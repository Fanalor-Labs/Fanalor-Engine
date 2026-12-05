# A model's animations are clips read out of its file, a cubic curve cut into linear keys within a tolerance (stage 154)

The overview's "Animation, prefabs and replication over both transforms"
and "Models: glTF", carried to authoring and import: the Timeline keys 3D
transforms and lights, the animator mixes them, and a glTF file's
animations play as clips over the model's own entities. It mirrors the 2D
entries "Property animation is clips of eased keys" and "A state machine
chooses the clip"; nothing about a clip, a player or the animator was
bent for 3D — the clip format, `Value`, `Mixing` and the player are stage
134's, unchanged.

- **Four properties** (`keyframes/property.rs`, `property/light3d.rs`):
  `Light3DColor`, `Light3DEnergy`, `Light3DRange` and `MeshColor`,
  appended to `Property::ALL` so every stored clip reads as it did (no
  migration row: no name changed). The light ones read and write whichever
  3D light the entity has — directional, then point, then spot; range is
  a point's or a spot's — so one clip flickers a torch whatever lamp it
  holds, as one 2D `LightColor` track does any 2D light. Energy and range
  are clamped at zero, a colour's alpha ignored (a light has none);
  `MeshColor` is `MeshInstance3D::color`, the tint a hit flash keys.
- **A model's animation is a sub-asset**: `hero.glb#Animation0` by index
  (Bevy's label) or `hero.glb#Animation/Walk` by name
  (`fanalor_assets::AnimationLabel`), split at the first `#` that ends a
  model file's name so a name holding `#` reads whole. A name an asset
  path would change (a `:`, a doubled `/`, a `..`) and a name an earlier
  animation shares are reached by index (`AnimationLabel::of`). A player
  names either kind of clip; `AnimationClips` loads both.
- **One store, an import hook** (`ron_store/importer.rs`): `RonAsset`
  gains `type Importer`, which claims the paths it reads (`NoImport` for
  state machines), and `RonStore` routes them to it: loaded, cached per
  source file, reloaded under their handles when the model, a buffer it
  read or its `.import.ron` changes (`Importer::changed`), and refused by
  `save` and `write` (`RonAssetError::Imported`: the file is its
  exporter's, as an instance of a model is never applied back to it).
  Players, synced sets, crossfades, layers and the animator take a model's
  clip as any `.anim.ron`, with no second code path.
- **Channels into tracks by path** (`keyframes/import.rs`,
  `import/convert.rs`): each node TRS channel is a track on
  `Import/Root/Cube` — the model prefab's import record, then the nodes'
  names — resolved from the player as every 2D clip's targets are, so
  every instance plays one clip onto its own entities and a mask by path
  works unchanged. A node a path cannot reach — named as a sibling is (a
  path finds the first), with a `/` in its name, outside the scene's tree
  — loses its channels, counted and said.
- **Interpolations**: `STEP` keys are `Ease::Step` keys and `LINEAR` keys
  `Ease::Linear` ones, value for value — a clip between two linear keys
  is a line, and a rotation a `slerp` the short way, as glTF's Appendix C
  says — so those clips *are* the file's channels (pinned to 10⁻⁴ rad,
  and exactly for a step). **`CUBICSPLINE` is cut into linear keys**: the
  clip's keys have eases, not tangents, so each segment is split into 1,
  2, 4 … up to `MAX_PIECES` (1024) equal pieces until the chord between
  cuts is within `CUBIC_TOLERANCE`/2 (5 × 10⁻⁵, scaled by the value's size
  past 1) of the Hermite curve at each piece's quarter, middle and three
  quarter points, and the curve's value at every cut is keyed — a cubic
  rotation normalised first, as the spec says. The spec asked for "a
  stated rate"; a tolerance is stated instead, because a rate keys a slow
  curve far more often than it needs and a fast one too seldom, and the
  test's promise (10⁻⁴ between keys) is what a person needs to know. A
  segment still off the tolerance at 1024 pieces (a curve bending very
  sharply near zero) is keyed at that and said once. `MAX_KEYS` (4 Mi)
  bounds what the cutting adds: once a model's clips hold that many keys,
  the file's own counted in the order read, the remaining cubic segments
  keep their own keys only, and that is said; the file's own keys are not
  cut — `Limits::animation_keys` (16 Mi) bounds them when it is read.
- **What others do with cubic**: **Godot** bakes at import — every
  `CUBICSPLINE` track is sampled at the scene's *bake FPS* (30 by default)
  into linear keys, a fixed rate that can miss a fast curve and keys a
  slow one 30 times a second. **Unity** (glTFast) keeps the curve:
  `AnimationCurve` keys carry in and out slopes, so a Hermite segment is a
  key pair with its tangents (scaled to the slope per second), and a
  rotation is four component curves renormalised when sampled. **Bevy**
  keeps the samples and evaluates the Hermite at run time
  (`CubicKeyframeCurve`, a rotation normalised after). Unity's and Bevy's
  are exact; ours is Godot's shape with an error bound instead of a rate,
  chosen because our clip format has no tangents and adding them — to the
  file, the Timeline, the mixer — is a format change with no second caller
  yet. Key tangents for every clip are Not yet; the cut is then a
  conversion an importer stops doing.
- **Looping is an import setting**, `looping: ["Walk"]` in
  `hero.glb.import.ron` (`ModelImport::looping`, by name or `Animation{n}`
  for an unnamed one) — Unity's per-clip *Loop Time*, Godot's per-animation
  loop mode in its import dock — since the file says nothing of it and the
  clip cannot be saved. The inspector's import section has a box per
  animation; saving it reloads the clips.
- **A model with animations gets a player**: its root's record holds an
  `AnimationPlayer` naming its first animation, **stopped** — Godot's
  imported `AnimationPlayer`, which plays nothing until told. A game sets
  `playing`, or an animator on the root chooses among the clips.
- **The file is read once for all its animations** (`fanalor_gltf::animations`,
  `fanalor_assets::read_animations`): its outline and channels, not its
  meshes or images, through the asset funnel and its limits (4096
  animations, 16 Mi keys a file). An animation's times must be `SCALAR`
  floats and its values `VEC3`/`VEC4` (floats, or normalised integers), or the file is refused; a
  channel whose times go back or repeat (glTF's strictly increase), whose
  values are not finite, whose counts do not pair, on morph target
  weights, on a node or with a sampler the file has not, or with a target
  or interpolation `gltf-json` cannot name, is left out and said **once
  per file**, a reload saying only what it had not (`ModelClips::warned`),
  as is an import settings file that will not read. The last three are
  stripped from the JSON before the document is made: an unknown name
  would fail validation and refuse the meshes too, and a stray node index
  is never validated by `gltf-json` and would panic `gltf`'s
  `Target::node` (api-notes). A model is read for its clips under the
  caps it is given (`ModelClips::set_limits`, as `Models::with_limits`).
- **The editor**:
  - The Timeline shows a `Transform3D` and a 3D light as it shows 2D
    ones; **record mode keys a 3D gizmo drag** — the move and turn the
    viewport writes, read against the pose as a 2D drag is.
  - A rotation key is edited as YXZ Euler degrees and stored as a
    quaternion, the inspector's hints (`EulerHints`, now generic over its
    key) keeping a key typed as 180° at 180° until another clip opens.
  - A clip read out of a model is shown, previewed and copied from, but
    read-only: Record, Undo, Redo, Paste, Cut, Delete and Save are
    refused or not offered, and a field moved edits a copy dropped at once
    (Unity shows an imported clip read-only the same way).
  - *Add animation player* is offered on a 3D entity; the clip field takes
    a model's label; a model instance's root has a menu of its
    animations.
- **Hot reload**: the watcher is told each buffer a model's clips read, so
  saving a `.bin` reloads them; a model file reloads its clips and then
  goes on to its prefab and parts, which a `.anim.ron` does not.

Pinned by `fanalor-gltf/tests/animations.rs` (a rotating cube's channels
read; unknown, morph and mismatched channels left out and counted with
the meshes still read; caps and an accessor past its view refused; times
going back), `keyframes/import/tests.rs` (an imported rotating cube's
clip against `Channel::sample` at every key and 420 times between: linear
rotation < 10⁻⁴ rad, step exact, cubic scale < 10⁻⁴; looping from the
settings and a re-export reloaded under the same handle; save refused;
unknown channels said once a read), `import/tests/play.rs` (an instance
plays its first animation when told; a crossfade between two imported
clips the short way; a layer masked to the cube moving it and its lid and
not the root), `keyframes/tests/lights3d.rs` (a torch's energy flickering
1, 0.4, 1.3, 0.7, 1 and its mesh flashing), `animator/tests/three_d.rs`
(a blend tree mixing turns, a crossfade slerping −5° and not 175°, a
layer masked to an arm), the editor's `timeline/record/tests/drag3d.rs` (a
3D gizmo move and turn keyed at the playhead as a `Vec3` and a
quaternion; a model's clip refusing every edit), and
`fanalor-core/tests/animation3d.rs` (a placed model playing headless, a
re-export taken mid-play, an unknown channel said once).

## Not yet

- Key tangents in the clip format, and importing `CUBICSPLINE` by them
  rather than cutting it into linear keys.
- `KHR_animation_pointer`: `gltf-json` 1.4 requires a channel's `node`,
  so a file with a pointer channel that has none is refused whole.
- Morph target weights (no morph targets are drawn); skins and joints —
  stage 155 drives them with these clips.
- A node named as its sibling is, as its parent's extra mesh part
  (`Cube 1`), or with a `/`, cannot be animated: a path would find the
  first (the model prefab's own rule).
- A turn of more than half a turn between two keys takes the short way —
  glTF's rule as much as ours; key it more often.
- Saving a copy of a model's clip as a `.anim.ron` to edit (copying its
  keys into one works); root motion; clip events.
