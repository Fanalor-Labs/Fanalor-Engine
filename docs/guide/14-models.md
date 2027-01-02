# 14. Models

0.5 reads glTF 2.0 — the format Blender, Maya, 3ds Max, Substance and
most asset stores export — as `.gltf` (JSON, its buffers inside as
`data:` URIs or beside it as `.bin` files) or `.glb` (one binary file).
A model's meshes, materials and images can be drawn by naming them; a
whole model is placed in a scene as an instance of its file — a prefab
made from it — that follows it on every re-export; its animations play as
clips, and a character bends by its skeleton. Its colliders are in
chapter 4 ("Models with colliders"), the courtyard's walking character in
chapter 13.

## Naming a model's parts

Put the file anywhere under the asset root — `assets/models/crate.glb`.
Each part of it has a path of its own, the file's path and a label after
`#`, numbered as the file numbers them:

| Path | What it is |
| --- | --- |
| `models/crate.glb#Mesh0/Primitive0` | the first mesh's first primitive: something a `MeshInstance3D` draws |
| `models/crate.glb#Material0` | the first material, as a surface material |
| `models/crate.glb#Image0` | the first image, as a texture |

A `MeshInstance3D` names a primitive as its mesh and a material as its
material:

```ron
"MeshInstance3D": (
    mesh: "models/crate.glb#Mesh0/Primitive0",
    material: Some(Path("models/crate.glb#Material0")),
),
```

The model is loaded the first time something names one of its parts, and
loaded once however many instances name it. `assets/scenes/models3d.ron`
draws `models/pair.gltf`'s two meshes this way.

A mesh in glTF is a list of primitives, one per material: a crate with a
wooden body and metal corners is one mesh of two primitives. Draw each
with its own `MeshInstance3D`.

## What is read

- **Meshes**: positions, normals, `TEXCOORD_0` and tangents; indexed or
  not; triangles, strips and fans. A mesh without normals is lit flat, as
  glTF asks. A mesh without tangents gets them generated with MikkTSpace —
  the algorithm the tools bake normal maps against — so a normal map reads
  as it was painted.
- **Materials**: glTF's metallic-roughness material, field for field, as a
  surface material's standard block: base colour and its texture,
  metallic, roughness and their texture, the normal map and its scale,
  occlusion and its strength, emissive colour, texture and
  `KHR_materials_emissive_strength`, alpha (`OPAQUE`, `MASK` and its
  cutoff, `BLEND`), double sided, `KHR_materials_unlit` and
  `KHR_texture_transform`.
- **Images**: PNG and JPEG, inside the file (a `.glb`'s buffer, a `data:`
  URI) or beside it. Colour textures are decoded from sRGB, data textures
  (normal, metallic-roughness, occlusion) read as written. Two models
  naming the same PNG beside them share one texture.
- **The node tree, cameras and `KHR_lights_punctual` lights** become an
  instance's entities (below).
- **Skins**: a skinned primitive's `JOINTS_0` and `WEIGHTS_0` — four
  joints a vertex, their weights made to add up to one — and each skin's
  joints and inverse bind matrices (below, *Characters*).

The editor's filter (`Linear` or `Nearest`) applies to a model's images as
to every texture; the file's own samplers are not read yet.

## What is refused

A model file is untrusted input — it arrives from an asset store, a
download, a collaborator. A file that fails any check below is refused
whole, never partly loaded, and the log says why:

```text
model models/crate.glb is refused: the file requires Draco mesh compression
(KHR_draco_mesh_compression), which this engine does not read; export it
without; its meshes draw as magenta cubes
```

- **An extension the file requires that is not read**: Draco and meshopt
  compression, KTX2/BasisU and WebP textures, quantized vertices. Export
  without the compression, or with PNG/JPEG textures. An extension a file
  only *uses* is read past, as glTF allows.
- **A URI the engine will not follow**: any scheme but `data:` (`http:`,
  `file:`), an absolute path, or a path that climbs out of the asset root.
  `../textures/wood.png` from `models/crate.gltf` is fine; it is
  `textures/wood.png`.
- **Data out of bounds**: an accessor reaching past its buffer, an index
  naming a vertex past the last, a buffer shorter than it says.
- **Sizes over the caps**: 512 MiB of file, of buffers read and of
  embedded images, 64 MiB of JSON, 16 million vertices and 48 million
  indices across the whole file (counted each time a primitive reads
  them), 16 million elements in one accessor, 16 384 primitives,
  65 536 nodes, 1 024 images, 4 096 materials. A texture larger than the
  GPU holds is refused from its header, before its pixels are decoded.
- **A node tree that is not a tree**: a node with two parents, a loop.
- **A skin that cannot pose its mesh**: one with no joints, or whose
  inverse bind matrices are not 4 × 4 floats, are fewer than its joints or
  are not numbers; a primitive with joints and no weights, or weights and
  no joints.

An instance naming a part of a refused model — or a part the model does
not have — draws a magenta cube, and says so once.

What is ignored is said once per file, with how often it occurs:
`COLOR_0` vertex colours, `TEXCOORD_1` and later UV sets, morph targets,
points and lines, `JOINTS_1`/`WEIGHTS_1` and later sets (a vertex is held
by four joints at most), and of the animations (below), the channels on
morph target weights.

## Importing a model into a scene

In the editor's asset browser a model's tile shows the model itself, lit
and framed whole from its front (+Z), drawn once and kept in
`.fanalor/thumbnails/`. Double-click it, or pick **Instantiate** in its menu,
and an instance of it is placed at the world origin and selected — one
undo entry. Drag it into the 3D view instead and the instance lands on
the surface under the pointer, or on the ground. In code, a model is spawned as any prefab is:

```rust
let model = AssetPath::new("models/car.glb")?;
let handle = prefabs.load(&model);
prefab::spawn(world, &registry, prefabs.get(handle), &Transform3D::default())?;
```

An instance is one entity per node of the file, under a root named after
the file (`car`) and its child `Import`, which holds the import scale:

- each node keeps its **name** and its **transform** (translation,
  rotation, scale) relative to its parent, so the instance is the model
  as the exporter composed it;
- a node with a mesh gets a `MeshInstance3D` naming its first primitive
  (`models/car.glb#Mesh0/Primitive0`) and its material (`#Material0`);
  each further primitive of the mesh is a child entity of its own;
- a node with a `KHR_lights_punctual` light gets a `DirectionalLight3D`,
  `PointLight3D` or `SpotLight3D`, its lux or candela converted to the
  engine's energy; a light with no range gets the default 5 m (the log
  says so once per model);
- a node with a camera gets a `Camera3D`, **inactive** — placing a model
  never takes over the game's view; turn it on from a game when wanted.
  A field of view or plane it cannot draw becomes the default.
- a file with animations gives the root an `AnimationPlayer` naming the
  first, stopped (below).

The root's transform is the instance's placement: move, turn and scale
the root freely.

## Instances follow their file

An instance is a prefab instance of the model (chapter 2's prefabs):
export the file again and every instance follows, in a running game as
in the editor — but for what the instance **overrides**. Recolour one
wheel, move the lamp, turn off a light: those changes are kept through
every re-export, and Revert puts them back to the file's.

What keeps an override attached is the node's **path**: its name and its
parents' names from the root. Keep the names in your 3D tool and the
overrides survive any other change — moved vertices, new materials, new
nodes elsewhere. A node with no name is `Node`. Two siblings with one
name (`Wheel`, `Wheel`) are told apart by their order among themselves —
so adding a third `Wheel` before them, or swapping two, moves an override
to whichever wheel now stands in its place: give such nodes distinct
names when they carry overrides. Names are compared exactly, byte for
byte. **Rename a node** and it is a new
node to the engine: the old one's entity goes, the renamed one arrives as
the file has it, and the log says which overrides were lost:

```text
models/car.glb no longer has Lamp: its overrides of PointLight3D are gone with it
```

An instance of a model cannot be applied back to the model — the `.glb`
is its exporter's — and is not opened in prefab mode. Change it through
its overrides, for every instance through the import settings, or make
a variant of it (below) to add what the file cannot hold.

## A variant of a model

A model holds what its 3D tool wrote: meshes, materials, lights, a
skeleton. A collider, a `Pickable`, a ragdoll or IK is the engine's, so
it goes on a **variant**: right-click the model in the asset browser,
**Create variant**, or press **Create variant** on an instance's root in
the inspector. `crate Variant.prefab.ron` appears beside `crate.glb` — a
prefab whose root is an instance of the model, overriding nothing yet.

Open it (double-click) and it is the model, in prefab mode: add a
`Collider3D` to the root, a child holding a light, a `Pickable` on a
node, move a node — each is the variant's override on the model, and
**Save** writes the variant, never the glTF. Place the variant in your
levels instead of the model: every instance has what you added.

Export the model again and the variant follows it, as any instance does
— moved nodes move, new nodes arrive — keeping what it added and what it
overrides. **Apply to prefab** on an instance of the variant writes the
variant; every other instance follows, and the `.glb` is never touched.

### Editing a prefab where it stands

**Open in context** on a 3D instance's inspector opens its prefab in
prefab mode with the scene drawn around it, at half its brightness,
where the instance stood: the view's camera sees it as it did, so a
door is fitted to its frame and a lamp to its wall. The scene is only
shown — a click on it selects nothing, it has no gizmo, and saving
writes the prefab alone. **In context** in prefab mode's bar turns it
off and on; **◀ Back** returns to the scene, as it was. The scene drawn
is a copy taken when the prefab opened, lit by the prefab's lights (or
the preview sun) and seen through the prefab's look. Asked while the
game plays, play stops first: the prefab opens where the instance was
placed, not where play moved it.

## Import settings

Beside a model, `car.glb.import.ron` says how its instances are made. A
missing file means every default, and a default is not written:

```ron
(
    scale: 0.01,
    materials: {
        "Wood": Path("materials/oak.material.ron"),
    },
    colliders: Convex,
    collision_names: false,
    looping: ["Walk"],
)
```

- **`scale`**: scales the whole model through its `Import` entity — 0.01
  for a file authored in centimetres — and its lights' ranges and its
  cameras' planes with it. Must be a positive number. An instance that
  moved one of the model's nodes still takes a new scale.
- **`materials`**: a surface material used instead of the file's, by the
  file's material name. A name the file does not have does nothing.
- **`colliders`**: `None` (the default), `Convex` (a hull per mesh) or
  `Mesh` (the triangles, for level geometry): a `Collider3D` beside each
  of the model's meshes, naming it. With no body the model is static
  geometry; a `RigidBody3D` on an instance's root makes it one moving
  compound of `Convex` hulls (chapter 4, "Models with colliders"). It
  applies to every node not named for collision (below), except a mesh
  whose own `UCX_` meshes stand for it.
- **`collision_names`**: true, the default, reads a node's name for
  its collider (below); `false` reads every name as a plain node, drawn.
- **`looping`**: the animations that start over at their end, by name —
  or `Animation1` for one the file left unnamed. The others play once
  and hold their last pose.

### Colliders by name

Name a node in your modelling tool and it makes its own collider, as
Godot's and Unreal's importers read names. Godot's suffixes, in any case,
after `-`, `_` or `$` — and before Blender's numbering of a duplicate,
which is kept (`Wall-col.001` is `Wall.001`):

| Node name | Drawn | Collides as |
| --- | --- | --- |
| `Wall-col` | yes | its triangles |
| `Rock-convcol` | yes | the hull round it |
| `Floor-colonly` | no | its triangles |
| `Hull-convcolonly` | no | its hull |

Unreal's prefixes, at the start of the name in any case (`ubx_Box` too,
as Unreal's current importer reads them), name a node that is never
drawn:

| Node name | Collides as |
| --- | --- |
| `UCX_Crate_01` | its hull |
| `UBX_Crate_01` | a box round its mesh, centred on it; a flat one is given 1 cm of thickness, said in the log |
| `USP_Ball` | a sphere round its mesh's corners |
| `UCP_Pole` | a capsule standing along y; one wider in x or z than tall, as its node's scale leaves it, is its hull, said in the log |

The entity is named without the suffix or prefix (`Wall`, `Crate_01`) —
unless a sibling has that name already (`Wall-col` beside `Wall`): then it
keeps its own, and still collides. A clip made for the node moves the
renamed entity. A collision node stays where the file has it: a
`UCX_Crate_01` beside `Crate` collides beside it, and under the
instance's `RigidBody3D` it is part of the body's compound.

`UCX_Crate_01` names its *render mesh*, `Crate` (`UCX_Crate`, or with
`_01`, `_02`…, in any case): a mesh with its own collision meshes
collides by them alone, and `colliders:` makes nothing for it — so an
arch made of two `UCX_` hulls keeps its opening. A prefixed node that
names no mesh of the model still collides, and the log says how many do,
so a misspelt name is seen.

A triangle collider is for level geometry — floors, walls — and refused
on a moving body; a hull or a shape can move. The courtyard's level
collides this way: its paving and garden are `-colonly` boxes under a
ground drawn in squares, its walls, tower and
flights `UBX_Walls_NN` and `UBX_Tower_NN` boxes, its basin a
`UCX_Fountain_01` hull.

Select an instance's root and the inspector shows them: edit, then
**Save import settings** — the file is written and every instance of the
model in the scene follows at once, keeping its overrides. Like Unity's
import settings, a Save is not undone by Undo: the file is the model's,
not the scene's, and edits made before it undo as before. If the file
changes on disk while you edit — a text editor, a teammate's commit —
the section reads it again (your edits kept, and said). Overrides a
Save lost with nodes are listed under it. Saving the file from a text
editor does the same in a running game. A settings file that will
not read is said in the log, and the model is imported with the defaults
rather than left out.

## Playing a model's animations

A file's animations are clips, named by the model's path and a label:
`models/hero.glb#Animation/Walk` by name, or `models/hero.glb#Animation0`
by its place in the file (the name is the one to use: it survives a
re-export that reorders them). They play wherever a `.anim.ron` does —
an `AnimationPlayer`, an animator's state or blend tree, a layer, a
crossfade (chapter 9) — over the instance's own entities, so every
instance of the model plays one clip onto its own parts:

```rust
let player = world.get_mut::<AnimationPlayer>(hero_root).expect("the model's player");
player.play(AssetPath::new("models/hero.glb#Animation/Walk")?);
```

An instance's root comes with a player naming the first animation,
**stopped**: placing a model never starts it moving. Tick **playing** in
the inspector, or set `playing` from a game. The inspector's
**animation** menu on the root lists the file's animations, and the
clip field takes a label typed or dropped. A layer's mask names the
parts by path from the root, as the clip does: `Import/Root/Arm` for the
node `Arm` under the file's top node `Root`.

Each node's translation, rotation and scale channel becomes a track on
that node's entity. `STEP` and `LINEAR` keys are kept as they are, so the
clip is the file's curve exactly (a rotation turns the short way, as glTF
says it should); a `CUBICSPLINE` curve is cut into linear keys until they
stay within 0.0001 of the curve, so a smooth swell plays smooth.

A model's clip is the exporter's: the **Timeline** shows it, previews it
and copies its keys — paste them into a `.anim.ron` of your own to make a
variant — but neither records into it nor saves it. Whether it loops is
in the import settings, above. Re-export the file, or save its `.bin` or
its settings, and every player of its clips takes the new curves where
it is.

What a clip cannot hold is said once per file: a channel on morph target
weights, a node named as its sibling or its parent's second mesh part
(`Cube 1`) is (a path would find the first) or with a `/`, a node the file
does not have, a target the engine does not know, keys whose times go
back or repeat, values that are not numbers.

## Characters

A character exported with a skeleton — an armature in Blender — comes in
bent by it. Its bones are the instance's own entities, one per joint
node, under the model's root like every other node: the hips, the knees,
a hand. Nothing else holds them, so the gizmo turns a knee, the model's
animations move them by name, and a sword parented to the hand swings
with it.

The entity drawing the skinned mesh carries a **Skin3D**: its joints by
path, as its clips name them (`Import/Hips/Thigh.L/Shin.L`), from its
**root** — how many parents up the paths start. The model gives each
instance the root of that instance, so two knights placed side by side
are bent by their own skeletons. A component you add by hand works the
same way: put it on the mesh's entity, set **root** to the entity the
joints hang from, and list them.

```ron
"Skin3D": (root: 2, joints: ["Import/Hip", "Import/Hip/Knee"], inverse_binds: [ ... ]),
```

Select the character and the 3D view draws its bones, from each joint to
the one above it, where they are this frame. The inspector lists the
joints, each an editable path; a path that names nothing — a bone renamed
in the file and not in the component — shows in yellow, and its vertices
stay where the mesh is rather than fly off, said once in the log. Type
the right path to fix it. **add joint** puts one at the end, bound at the
identity (glTF's bind when a file gives none; an empty path is the root
itself), and **remove** takes one out with its bind — the joints after it
move up a place, and the vertices naming them by place follow. Each joint
has one inverse bind; a file with fewer binds than joints binds the rest
at the identity, one with more leaves the rest unused, and the inspector
says so in yellow. A skin of more than 256 joints
is refused with the reason and drawn unbent: 256 is what one uniform
block holds on WebGL2, so it is the limit everywhere.

Every skinned character is a draw of its own, posed on the CPU (a joint
matrix each) and bent on the GPU; it is culled by where its joints are,
not where it stood when it was bound, so a leg kicked out of its box
still draws, casts its shadow and is picked as it is drawn.

`scenes/skinned3d.ron` places `models/walker.gltf`, a leg of two joints
whose walk bends the knee a quarter turn.

## Reaching and looking

A clip moves a character as it was made to; **inverse kinematics** bends
it to the world it is in — a foot onto the step under it, a hand onto a
rail, a head towards whoever walks up. Two components, each on the joint
the bend ends at:

- **`TwoBoneIk3D`** on a limb's tip (a foot, a hand): its parent (the
  knee, the elbow) and grandparent (the hip, the shoulder) turn so the tip
  reaches `target`, the middle joint pointing towards `pole` — put a pole
  ahead of a knee or behind an elbow; with none, the limb keeps the plane
  it bends in. **align tip** gives the tip the target's rotation too.
- **`LookAt3D`** on a joint (a head, a spine): turns it so its `forward`
  — in the joint's own space: −Z by default, **+Z for a glTF character's
  face** — points at `target`, at most `limit_degrees` from where the clip
  points it.

Targets and poles are paths of names from an ancestor `root` parents up
from the joint, as a skin's joints are, so every copy of a prefab
reaches for its own: a target beside the character's model and a `root`
that climbs to the model. **weight** mixes the clip's pose (0) with the
solved one (1); a game fades it in and out. IK runs once a frame while
the game plays — after the clips, the physics and the game's
`late_update`, before the camera — and not while you edit. Select the
joint and the 3D view draws the limb, its target and its pole; when a
limb cannot be solved, its inspector says why (no target under that
path, a tip with no grandparent, …).

```ron
"TwoBoneIk3D": (target: "FootTargetL", pole: Some("KneePoleL"), root: 6),
"LookAt3D": (target: "LookTarget", root: 5, forward: (0.0, 0.0, 1.0), limit_degrees: 60.0),
```

A game places the targets in **`Game::late_update`**, which runs once the
clips have posed the body (in `update` the clips have not run yet, and
would overwrite a moved hip):

```rust
fn late_update(&mut self, tick: &mut Tick<'_>) {
    // A ray down from each foot; the target on what it meets.
}
```

The courtyard's players stand on the tower's flights this way
(`games/courtyard/src/feet.rs`: the hips eased down for the lowest
planted foot, each leg aimed at the ground under its foot) and turn
their heads to each other within 4 m (`src/gaze.rs`). Cast each foot's
ray from inside the character's capsule and stand it only on what a
character could stand on — not a solid the ray starts inside, not a
slope too steep, not a crate it pushes (`feet/ground.rs`) — or a toe
poked into a wall is lifted onto its top.

## Falling as a ragdoll

A **`Ragdoll3D`** on a model's root makes the character fall as a body
when it is knocked down: one bone for each joint that gets a body — a
box for the pelvis and the chest, a capsule down each arm and leg, a
sphere for the head — each with its shape placed in the joint's space,
a mass in kilograms, and a link to the bone above it: a **ball** turning
within a cone and a twist (a shoulder, a hip, a neck), a **hinge**
turning about one axis within a limit (an elbow, a knee), or **fixed**.
A bone names its joint by path from the model's root, as the clips do.

```ron
"Ragdoll3D": (
    bones: [
        (joint: "Import/Hips", shape: Box(half_extents: (0.15, 0.08, 0.1)), mass: 12.0),
        (joint: "Import/Hips/ThighL", shape: Capsule(half_height: 0.21, radius: 0.07),
         offset: (0.0, -0.21, 0.0), mass: 8.0,
         link: Ball(axis: (0.0, -1.0, 0.0), cone_limit: Some(1.05), twist_limit: None)),
        (joint: "Import/Hips/ThighL/ShinL", shape: Capsule(half_height: 0.24, radius: 0.06),
         offset: (0.0, -0.24, 0.0), mass: 4.0,
         link: Hinge(axis: (1.0, 0.0, 0.0), limit: Some((lower: 0.0, upper: 2.4)))),
    ],
),
```

A game switches it with **`active`**. The frame it turns on, each bone's
body appears where its joint is drawn, moving as the joint moved — a
character felled mid-run falls forward, one just teleported (a joint
faster than `max_start_speed`, 50 m/s) at rest — and from then on the
physics moves the bodies and the joints follow them; the clips keep
running underneath but say no events, and IK leaves those joints alone.
Switch it off, or despawn one of its joints, and the bodies go: the
clips pose the character again that frame. The bodies are the game's
while it plays: they are not saved, not in the hierarchy, never
replicated, and a character never bumps into one — a ragdoll is for
show, so each player's machine falls its own. A click does meet one: a
fallen body hides what lies behind it from a pick ray.

```rust
if let Some(ragdoll) = tick.world.get_mut::<Ragdoll3D>(model) {
    ragdoll.active = stunned;
}
```

Angles are radians, measured from the pose the model was made in. The
inspector shows whether it is on and, when it cannot fall (a bone whose
joint is not there, two bones on one joint), why. You rarely write one
by hand: **Create ragdoll** in the inspector makes it from the model's
skeleton, and the 3D view shows its bodies where they will fall
(chapter 13, *A ragdoll from its skeleton*).

## Changing a model

Save the file again and every part follows: the meshes, materials and
images swap their contents under the handles they had, so every instance
drawing them draws the new ones, with nothing in the scene changed. A
`.bin` beside a `.gltf` reloads the model too — its meshes and its skins'
inverse binds, under any name the file gives it, and even when it was
missing at first. A save that fails a check
keeps what was loaded and warns — an exporter's half-written file never
turns a scene magenta. A primitive the new file no longer has draws the
magenta cube. A material or image the new file dropped stays in its store
(nothing draws it unless something still names it) until the scene is
loaded again.

## Not yet

- Replacing a material that has no name, per-node import options.
- In context in the 2D view, and the scene around a prefab lit by its
  own lights and seen through its own camera's look.
- Godot's other suffixes (`-rigid`, `-navmesh`, `-noimp`, …), Unreal's
  legacy `MCDCX_`, a `-convcolonly` decomposed into several hulls, and
  colliders from glTF's physics extensions (`OMI_physics_shape`).
- Loading a large model without a hitch: its first load is parsed on the
  frame it is first drawn (thumbnails: one a frame, then kept on disk).
- Telling same-named siblings apart when they are reordered; undoing a
  Save of import settings.
- More than four joints a vertex; a skin's inverse binds shared by its
  instances rather than stored in each; picking a bone in the 3D view
  (pick its entity in the hierarchy).
- IK chains longer than two bones (FABRIK, CCD), a foot turned to the
  ground's slope, joint limits, and IK while editing.
- Getting up from a fall smoothly rather than snapping to the clip, a
  ragdoll for part of a body, and Create ragdoll picking a humanoid's
  bones (a rig with fingers gets a capsule per finger joint) or making
  hinges at the elbows and knees.
- An animation's morph target weights; a cubic curve kept with its
  tangents rather than cut into keys; `KHR_animation_pointer` (a file
  holding one is refused).
- The file's texture samplers (wrapping, filtering), a texture reading
  `TEXCOORD_1`, a different `KHR_texture_transform` per texture (the base
  colour's applies to all), sparse accessors, morph targets.
- Compressed meshes and textures (Draco, meshopt, KTX2/BasisU, WebP).
