# 3D: a parallel subsystem (stage 132+)

**Built in 0.5** (stages 132–161, played together in 162), **grown in
0.6** (stages 173a–183, played together in 186) and **made to look better
in 0.7** (stages 188–195, played together in 196). This is the shape 0.5
built and the two after it extended. Each part below says which stage built it, and
the stage's decision holds the detail and its **Not yet** list; what is
still left out is under "Not in 0.5" at the end. It replaces the direction
recorded in "When 3D arrives: one world, two render paths", which it keeps
and makes concrete; the user's priorities and the shape's reasons are
"3D is a parallel subsystem in the one world; names come in pairs".

With 0.5 a user runs `cargo xtask new-game my-game --3d`, drops a glTF
character and level into the editor's 3D view, lights it in simple or
physical units, gives it physics, mouse look and a third-person camera,
animates it, puts a 2D HUD and a billboard over it, hears it in 3D, plays
it with friends over a LAN or a dedicated server and ships it to the web;
`games/courtyard` shows all of it.

With 0.6 the character's feet stand on the ground and its head turns to
look (two-bone IK and a look-at, solved after the clips and the new
`Game::late_update`), its footsteps come from its clips' events, and it
falls as a ragdoll the editor made from its skeleton; the level collides
by its own meshes' names (`-col`, `UCX_`, …); a click or a tap on a 3D
object reaches the game as a pointer event, and a UI panel stands in the
world and is pressed through the same ray; the editor snaps to surfaces,
floors and vertices, gives a model a variant to add components to, edits
a prefab where it stands in its scene and shows every asset as a
thumbnail. The 2D types whose 3D twin exists all carry `2D` now, and the
0.4 names are gone ("Naming").

With 0.7 a ground does not shimmer far away and blends up to eight painted
layers in one material; a torch and a spot light cast shadows; a footprint,
a scorch or the ring of an area is a `Decal3D` over whatever is there; fire,
smoke, dust and sparks are `ParticleEmitter3D`s; corners and contacts keep
out the sky's light; and the player picks low, medium or high, a phone
starting at low. The lit stage reads 14 of WebGL2's 16 textures with all of
it. Its cost on a real GPU is not measured: every figure in those decisions
is a software rasterizer's.

| Stage | What, and where it is below | Decision |
| --- | --- | --- |
| 132 | "Naming", "The migration" | [2D types are named for their dimension, and scene files are version 2](132-2d-types-are-named-for-their-dimension-and-scene.md) |
| 133 | `Transform3D` ("Conventions of the 3D world"), the hierarchy in both dimensions, `Placement` ("Animation, prefabs and replication") | [`Transform3D` and the hierarchy in two dimensions](133-transform3d-and-the-hierarchy-in-two-dimensions.md) |
| 134 | 3D keyframes, interpolation, prediction and interest ("Animation, prefabs and replication") | [A 3D transform is keyed, drawn between snapshots and placed for interest](134-a-3d-transform-is-keyed-drawn-between-snapshots.md) |
| 135 | The depth pass, `Camera3D`, meshes, culling, instancing ("The 3D pass", the camera in "Conventions") | [A 3D camera draws meshes through a reversed-Z depth pass](135-a-3d-camera-draws-meshes-through-a-reversed-z.md) |
| 136 | "One frame, both worlds"; HDR, MSAA, the tone curves | [2D and 3D cameras draw one frame by priority](136-2d-and-3d-cameras-draw-one-frame-by-priority-a.md) |
| 137 | Standard surface materials; one sun and the ambient ("Materials", "Lights") | [A mesh draws through a standard surface material](137-a-mesh-draws-through-a-standard-surface-material.md) |
| 138 | Custom surface materials; every pass runs the material ("Materials") | [A surface material may write its own `surface()`](138-a-surface-material-may-write-its-own-surface.md) |
| 139 | Point, spot and several suns, the per-object list, sky colours, fog ("Lights") | [A view's lights are one array](139-a-views-lights-are-one-array-each-instance-is.md) |
| 140 | Cascaded directional shadows ("Lights") | [One sun a view casts shadows, through cascades](140-one-sun-a-view-casts-shadows-through-cascades.md) |
| 141 | The HDR panorama and image-based light ("Lights") | [A sky lights by nine harmonics and a cube](141-a-sky-lights-by-nine-harmonics-and-a-cube.md) |
| 142 | Light units and exposure ("Lights") | [Light is authored in simple or physical units](142-light-is-authored-in-simple-or-physical-units.md) |
| 143 | glTF parsing and assets ("Models: glTF") | [A glTF file is parsed from bytes, refused whole or stored as parts](143-a-gltf-file-is-parsed-from-bytes-refused-whole.md) |
| 144 | A model as a prefab ("Models: glTF") | [A model is a prefab its file generates](144-a-model-is-a-prefab-its-file-generates-its.md) |
| 145 | The 3D view, its camera, grid and preview light ("The editor in 3D") | [The editor's 3D view is a pivot, a turn and a distance](145-the-editors-3d-view-is-a-pivot-a-turn-and-a.md) |
| 146 | Picking, the marquee, the drop, the outline ("The editor in 3D") | [The 3D view picks through an ID pass](146-the-3d-view-picks-through-an-id-pass-read-back-a.md) |
| 147 | Gizmos, overlays, the camera inset ("The editor in 3D") | [The 3D gizmo is the 2D one's screen-space handles](147-the-3d-gizmo-is-the-2d-ones-screen-space-handles.md) |
| 148 | Bodies, colliders, the step, the solver, the gate ("Physics") | [3D bodies step through parry's manifolds and our TGS Soft](148-3d-bodies-step-through-parrys-manifolds-and-our.md) |
| 149 | Compounds, sleeping islands, layers, sensors, events ("Physics") | [A collider joins the nearest body above it](149-a-collider-joins-the-nearest-body-above-it.md) |
| 150 | "Fixed-step pose interpolation, both dimensions" | [A body is drawn between its last two ticks](150-a-body-is-drawn-between-its-last-two-ticks.md) |
| 151 | "Mouse look" | [Mouse look is a rate beside the stick](151-mouse-look-is-a-rate-beside-the-stick-and-a.md) |
| 152 | Queries, continuous collision, `CharacterBody3D`, `CameraFollow3D` ("Physics") | [A 3D character is cast and slid as 2D's](152-characters-and-rigs-in-3d.md) |
| 153 | Joints ("Physics") | [3D joints are 2D's solver with Jolt's angles](153-3d-joints-are-2ds-solver-with-3d-angles.md) |
| 154 | 3D authoring in the Timeline, a model's clips ("Models: glTF", "Animation") | [A model's animations are clips read out of its file](154-a-models-animations-are-clips-read-out-of.md) |
| 155 | Skeletal skinning ("The 3D pass", "Models: glTF", "Animation") | [A skinned mesh is bent by joint entities named by path](155-a-skinned-mesh-is-bent-by-joint-entities-named.md) |
| 156 | The wire form and 3D lag compensation ("Animation, prefabs and replication") | [A 3D transform travels as its smallest three](156-a-3d-transform-travels-as-its-smallest-three.md) |
| 157 | "2.5D bridges" | [A 3D sprite is a quad through a generated surface](157-a-3d-sprite-is-a-quad-through-a-generated.md) |
| 158 | "3D audio" | [A sound is heard by the listener of its own dimension](158-a-sound-is-heard-by-the-listener-of-its-own.md) |
| 159 | `cargo xtask new-game --3d` | [A 3D game is the same crate from 3D defaults](159-a-3d-game-is-the-same-crate-from-3d-defaults.md) |
| 160 | "The sample: `games/courtyard`", the one-shot in "3D audio" | [The 3D sample is generated in-house](160-the-3d-sample-is-generated-in-house-and-its.md) |
| 161 | The courtyard networked ("The sample") | [The courtyard plays networked](161-the-courtyard-plays-networked-the-server-owns.md) |
| 162 | Everything, played together | [The 0.5 stages played together](162-the-0-5-stages-played-together.md) |
| 166 (0.5.1) | A model's mesh colliders on a headless server ("Models: glTF") | [A model loads without a device; its images wait for one](166-a-model-loads-without-a-device-its-images-wait.md) |
| 170b (0.5.1) | The `--3d` template on a phone, and a jump ("Mouse look") | [The templates play on a phone and jump off the floor](170b-the-templates-play-on-a-phone-and-jump-off-the-floor.md) |
| 171 (0.5.1) | The courtyard on a phone ("The sample") | [The courtyard plays on a phone: its stick is its speed](171-the-courtyard-plays-on-a-phone-its-stick-is-its-speed.md) |
| 172 (0.5.1) | Everything in 0.5.1, played together | [The 0.5.1 stages played together](172-the-0-5-1-stages-played-together.md) |
| 173a (0.6) | The 0.4 aliases removed ("Naming", "The migration") | [The 0.4 names go; the options are one file](173a-the-0-4-names-go-and-the-options-are-one-file.md) |
| 173b (0.6) | The 2D names whose twin exists suffixed, the API a patch keeps ("Naming") | [From 0.6, a patch keeps the API](173b-from-0-6-a-patch-keeps-the-api.md) |
| 174 (0.6) | A model's collision meshes by name; the courtyard's level by them ("Models: glTF", "The sample") | [A model's collision meshes are named `-col` and `UCX_`](174-a-models-collision-meshes-are-named-col-and-ucx.md) |
| 176 (0.6) | 3D IK: a two-bone limb and a look-at, `Game::late_update`, scene format version 3 ("Animation, prefabs and replication", "Naming", "The migration", "The sample") | [A 3D limb reaches by two bones and a pole](176-a-3d-limb-reaches-by-two-bones-and-a-pole.md) |
| 177a (0.6) | Ragdolls simulated: bodies at the root driving a model's joints ("Physics", "Animation, prefabs and replication") | [A ragdoll is bodies at the root; its bones follow](177a-a-ragdoll-is-bodies-at-the-root-its-bones-follow.md) |
| 177b (0.6) | Ragdolls made from a skin, edited and drawn in the 3D view; the courtyard's stun ("Physics", "The editor in 3D", "The sample") | [A ragdoll is made from its skin in the 3D view](177b-a-ragdoll-is-made-from-its-skin-in-the-3d-view.md) |
| 178 (0.6) | Clicks on 3D surfaces: `Pickable` and pointer events ("2.5D bridges", "The sample") | [A click in the world is a ray through the colliders](178-a-click-in-the-world-is-a-ray-through-the-colliders.md) |
| 179a (0.6) | A UI panel in the 3D world, drawn into its own texture ("2.5D bridges") | [A world UI is a panel drawn into its own texture](179a-a-world-ui-is-a-panel-drawn-into-its-own-texture.md) |
| 179b (0.6) | A UI panel pressed through the pointer's ray ("2.5D bridges", "The sample") | [A pointer reaches a panel through its plane](179b-a-pointer-reaches-a-panel-through-its-plane.md) |
| 180 (0.6) | Snapping to a surface, the floor and a vertex; the grid facing an axis view ("The editor in 3D") | [3D snapping lands on what is drawn](180-3d-snapping-lands-on-what-is-drawn.md) |
| 181 (0.6) | A world drawn alone or merged into the 3D view ("The editor in 3D") | [A world is drawn on its own, for previews and context](181-a-world-is-drawn-on-its-own-for-previews-and-context.md) |
| 182 (0.6) | A model's variant; a prefab edited in context ("The editor in 3D", "Models: glTF") | [A model gets a variant, and a prefab is edited in its scene](182-a-model-gets-a-variant-and-a-prefab-is-edited-in-its-scene.md) |
| 183 (0.6) | Asset thumbnails: 3D prefabs and models through a side world, kept on disk ("The editor in 3D") | [A thumbnail is drawn per kind and kept on disk](183-a-thumbnail-is-drawn-per-kind-and-kept-on-disk.md) |
| 186 (0.6) | Everything in 0.6, played together; the courtyard's mouse look only while the cursor is held ("The sample") | [The 0.6 stages played together](186-the-0-6-stages-played-together.md) |
| 188 (0.7) | Surface textures with smaller levels made for what reads them, and the anisotropy ("Materials", "Where settings live") | [A surface asks for a picture's levels by what it reads](188-a-surface-asks-for-a-pictures-levels-by-what-it-reads.md) |
| 189 (0.7) | A material's four textures, each of which may hold layers; the ground that ships ("Materials") | [A material's texture may hold layers](189-a-materials-texture-may-hold-layers.md) |
| 190 (0.7) | Point and spot lights cast shadows through tiles of one more layer ("Lights, shadows and the environment") | [Point and spot lights cast through tiles of one layer](190-point-and-spot-lights-cast-through-tiles.md) |
| 191 (0.7) | `Decal3D`: pictures, discs and rings laid over the surfaces in a box, read before the light ("The 3D pass") | [A decal is read in the lit shader, before the light](191-a-decal-is-read-in-the-lit-shader-before-the-light.md) |
| 192a (0.7) | What 2D's particles and 3D's will share, as functions of values; `ParticleEmitter2D`, scene format version 4 ("Naming", "The migration") | [What particles of both dimensions share](192a-what-particles-of-both-dimensions-share.md) |
| 192b (0.7) | `ParticleEmitter3D`: simulated on the CPU, one instanced draw an emitter among the blended ("The 3D pass") | [A 3D emitter is one instanced draw among the blended](192b-a-3d-emitter-is-one-instanced-draw-among-the-blended.md) |
| 193 (0.7) | Ambient occlusion from a depth drawn first; particles that fade by the same depth ("The 3D pass", "Lights, shadows and the environment", "Where settings live") | [Corners darken by the depth drawn first](193-corners-darken-by-the-depth-drawn-first.md) |
| 194 (0.7) | The player picks low, medium or high: what each draws of the project's settings, on the options screen and from a tick ("Where settings live") | [A lower quality is the most a level draws](194-a-lower-quality-is-the-most-a-level-draws.md) |
| 195 (0.7) | The courtyard with all of it: a ground of layers, a torch, footprints, dust, the tag's ring, the options ("The sample") | [The courtyard uses what 0.7 added, together](195-the-courtyard-uses-what-0-7-added-together.md) |
| 196 (0.7) | Everything in 0.7, played together: one scene with all of it, as a test | [The 0.7 stages played together](196-the-0-7-stages-played-together.md) |
| d164 (0.6.2) | A material's `vertex_offset()`: wind and sway in every pass, its culling margin ("Materials") | [A material moves its vertices by an offset in the world](d164-a-material-moves-its-vertices-by-an-offset-in.md) |
| d165 (0.6.3) | A query's and a character's move's cost: a tree of bounds kept up to date by what was written ("Physics") | [A 3D query looks only at the colliders near it](d165-a-query-looks-only-at-the-colliders-near-it.md) |
| d169 (0.6.4) | Eight textures of a material's own, all sixteen of a stage taken; undone by 189 ("Materials") | [A surface material has eight textures of its own](d169-a-surface-material-has-eight-textures-of-its-own.md) |
| d172 (0.6.4) | A mesh collider in a world with no body: built by the query that meets it ("Physics", "Models: glTF") | [A mesh is solid whether or not a step runs](d172-a-mesh-is-solid-whether-or-not-a-step-runs.md) |

## The rule: shared above the geometry, separate where it differs

3D is a second subsystem beside 2D in the **same engine and the same
`World`**, Godot-shaped: two transforms, two cameras, two physics engines,
two render paths, and one of everything else.

| Shared by 2D and 3D | Separate, one per dimension |
| --- | --- |
| `fanalor-ecs`, the `World`, `SceneId`, `Name`, `Parent` | `Transform2D` / `Transform3D`, and the composed `WorldTransforms2D` / `WorldTransforms3D` |
| Assets, handles, hot reload, the asset root and the web funnel | `Camera2D` / `Camera3D` |
| Scenes, prefabs, variants, overrides, the component registry | `fanalor-physics2d` / `fanalor-physics3d`, with `RigidBody2D`/`3D`, `Collider2D`/`3D`, `CharacterBody2D`/`3D`, `Joint2D`/`3D` |
| The editor shell: dock, hierarchy, inspector, undo, play mode, console, asset browser, bridge, MCP | The viewport's scene view: a 2D view and a 3D view, chosen per scene |
| Audio: `AudioSource`, `AudioListener`, buses, the mixer | The spatialiser's maths: a pan in the plane, a pan around a listener's head |
| Input, actions, gamepads, touch, mouse look | The 2D painter's-order pass / the 3D depth-tested pass |
| Networking and replication: snapshots, deltas, interpolation, prediction, interest, lag compensation, the lobby | The wire form of each transform; the rewound shapes of each physics |
| UI and the HUD (screen space, already neither) | 2D lights and shadows / 3D lights and shadow maps |
| Keyframes, the animator, the timeline; fixed-step pose interpolation | The properties each transform offers to a clip |
| `PhysicsMaterial`, `CollisionLayers`, `Sensor`, `Replicated`, `NetOwner`, `LagCompensated`, `SpriteAnimation` — marks and numbers with no geometry in them | `Sprite2D` / `Sprite3D` |

**2D is never "3D with z = 0".** The 2D pass keeps no depth buffer,
`Vertex2D::position` stays `[f32; 2]`, `Transform2D` stays `Vec2` + angle,
`sort_order` stays a 2D-only concept. 3D sorts by depth and has no
`sort_order`; 2D sorts by key and has no depth. A system both dimensions
use is made generic over the two by a trait or a two-variant enum — never by
widening the 2D type until it can hold the 3D one.

**One frame can hold both**: by default the 3D world is drawn first, then
the 2D world layers over it, then the UI/HUD once over everything ("One
frame, both worlds", below).

**Nothing locks a project to a dimension.** A scene holds whichever
components it holds and the editor's viewport shows the view that scene
asks for. The only project-level choice is which view a *new* scene opens
in (`editor.ron`'s `default_view`, below) — a convenience `cargo xtask
new-game --3d` sets, like every other default it changes.

## What the established engines do, and what we take

| Engine | What it does | What Fanalor takes |
| --- | --- | --- |
| **Godot 4** | `Node2D` and `Node3D` are separate trees; the `RenderingServer` has a canvas API and a scene API with their own renderers; `PhysicsServer2D` and `PhysicsServer3D` are separate, and since 4.6 new projects default to Jolt rather than Godot's own 3D physics. `Sprite3D` puts a 2D picture in a 3D world; a `SubViewport` renders a world into a `ViewportTexture` any material can show. The Mobile and Compatibility renderers light each mesh with at most 8 omni + 8 spot lights; Forward+ clusters. Light energy is unitless by default; "physical light units" is a project setting. Physics interpolation (4.3) is a project setting | The split itself and its paired names; `Sprite3D` with Godot's billboard modes; render-to-texture as a camera into a texture, which stage 84 already built Godot's way; the per-object light list as the first lighting model, because it is what runs on WebGL2; unitless energy by default with physical units as a project opt-in; physics interpolation as a project setting; and the evidence from 4.6 that 3D collision geometry is the wrong place to be original |
| **Unity** | 2D and 3D project templates differ only in defaults; `Physics` and `Physics2D` are separate engines with separate components (`Rigidbody`/`Rigidbody2D`, `Collider`/`Collider2D`), and child colliders join their parent rigidbody as a compound; `Rigidbody.interpolation`; URP has a 2D Renderer and a Universal (3D) Renderer; cameras stack, a base then overlays; the editor picks by rendering object IDs | Templates as defaults only; paired component names a user can guess; compound bodies from child colliders; overlays over a base for one screen; picking by an ID pass |
| **Bevy** | One `World`, one `Transform` (always 3D); a `Camera2d` runs the `Core2d` render graph and a `Camera3d` runs `Core3d`; a reversed-Z infinite perspective; glTF sub-assets named by label (`model.glb#Mesh0/Primitive0`); `Mesh2d` / `Mesh3d` components; `bevy_mikktspace` for tangents | Per-camera choice of pipeline (a camera's dimension picks its pass); reversed-Z with an infinite far plane; `#label` sub-asset paths; `bevy_mikktspace`. **Not** the shared transform: our storage is one sparse set per component, so a 2D entity pays nothing for a 3D transform it does not have — the reason recorded in "When 3D arrives" stands |
| **Avian** (Bevy's ECS-native physics) | Collision geometry from `parry`, its own solver, bodies stored in place in the ECS — written to avoid `bevy_rapier`'s second world; child colliders form compounds | The shape of `fanalor-physics3d` (below) |
| **Unreal** | The Replication Graph's spatial node is a **2D** grid (`GridSpatialization2D`) for 3D worlds; Paper2D sprites are quads in the 3D world; auto-exposure from scene luminance | Interest management for 3D over the ground plane with the existing grid; sprites in 3D as quads of the 3D pass; eye adaptation as an exposure mode |
| **Filament / glTF 2.0** | Metallic-roughness PBR: GGX, height-correlated Smith, Schlick Fresnel, Lambert diffuse; photometric lights with an EV100 camera exposure; the glTF material is exactly these inputs | The standard material: what a glTF file says is what we draw; the photometric model behind both light-unit views |

## Conventions of the 3D world

**Built (stage 133)** for the transform: `Transform3D`, its Euler view and
the inspector's hint; **(stage 135)** for the camera and the projection:
`Camera3D` looks down −Z through `View3D`, reversed as written below.

- **Y up, right-handed, forward is −Z, one unit is a metre.** glTF's
  convention, and Godot's and Bevy's; a glTF file needs no axis conversion.
  2D is Y up too, so "up" means the same thing in both.
- **`Transform3D` is `translation: Vec3`, `rotation: Quat`, `scale: Vec3`**,
  composed scale → rotate → translate (as 2D). A file stores the quaternion
  — exact, no gimbal lock, no order ambiguity. The inspector shows Euler
  angles in degrees, in Godot's YXZ order, and keeps an editor-side hint
  per entity so a field typed as 180° stays 180° instead of jumping to its
  equivalent (Unity's `m_LocalEulerAnglesHint`, kept in the editor rather
  than the file).
- A camera, a spot light and a directional light look down their entity's
  **−Z**; a billboard faces **+Z** toward the camera.
- **Projection**: `glam::camera::rh::proj::directx::*` (Z in `[0, 1]`, Y up:
  wgpu's NDC). The infinite reversed perspective is
  `perspective_infinite_reverse`; a finite reversed one is `perspective(fov,
  aspect, far, near)` and a reversed orthographic one `orthographic(…, far,
  near)` — glam has no named variants, and asserts only that both are
  positive. Default `near` is **0.1 m** (Bevy's; Unity uses 0.3, Godot
  0.05).

## Naming

1. **A name carries a dimension when the other dimension has, or in the same
   release gets, a component of the same role.** Both twins are suffixed:
   `Transform2D`/`Transform3D`, `Camera2D`/`Camera3D`, `Sprite2D`/`Sprite3D`,
   `RigidBody2D`/`RigidBody3D`, `Collider2D`/`Collider3D`,
   `CharacterBody2D`/`CharacterBody3D`, `Joint2D`/`Joint3D`,
   `PointLight2D`/`PointLight3D`. Godot's rule, which is also why its users
   can guess our names. Events follow it too: `CollisionEvent2D`/`3D`, and
   (stage 153) `JointBroken2D`/`JointBroken3D`, the 2D one renamed with a
   deprecated alias, removed in 0.6 (173a).
2. **A 2D component with no twin keeps its name** (`Tilemap`, `Parallax`,
   `Text`). When its twin lands, both are renamed through the migration
   table stage 132 built — one more entry, not a new mechanism. **A new 3D component always carries `3D`**, twin or not
   (`MeshInstance3D`, `Environment3D`, `Skin3D`, Godot's names): an
   unsuffixed name has meant 2D for four releases.
3. **Shared components have no suffix**: `AudioSource`, `AudioListener`,
   `PhysicsMaterial`, `CollisionLayers`, `Sensor`, `Replicated`,
   `LagCompensated`, `SpriteAnimation` (it drives a frame index on
   whichever sprite the entity has), every `Ui*`.
4. **No 2D concept is named after an axis it is not.** `sort_order` stays;
   nothing in 2D is called `z`, `depth` or `z_index`. 3D has no
   `sort_order` — depth decides.
5. **Render-level twins follow the scene's**: the view maths in
   `fanalor-render` is `View2D` / `View3D` (the scene's `Camera2D` is the
   component; `fanalor-render`'s old `Camera2D` became `View2D`, with **no**
   deprecated alias — it would have collided with `fanalor_scene::Camera2D`
   in a glob import), vertex types are `Vertex2D` / `Vertex3D`.
6. **Functions follow their types**: the hierarchy's `world_matrix`,
   `world_transform`, `set_world_transform` and `parent_matrix` became
   `…_2d` in stage 132, so their `…_3d` twins are guessable.
7. **Crates are suffixed when their twin exists**: the 2D physics crate
   (`voltra-physics` in 0.4, `fanalor-physics` after the project's rename)
   became `fanalor-physics2d` in stage 148, which created
   `fanalor-physics3d`.
   Game-facing types of a dimension crate carry the suffix too
   (`PhysicsWorld2D`, `RayHit3D`), so one file can import both without
   aliasing.
8. **Clip properties are named by what they write.** Transform properties
   per dimension (`Translation2D`, `Rotation3D`, …). The sprite properties
   (`SpriteColor`, `SpriteFrame`) key whichever sprite the entity has, as
   `SpriteAnimation` does. The 2D light properties become
   `PointLight2DColor`/`Intensity`/`Radius`; 3D lights get `Light3DColor`,
   `Light3DEnergy`, `Light3DRange` (any 3D light kind, so a torch can
   flicker) and meshes `MeshColor`.
9. **A registered name is written once**: every registered type has a
   `NAME` const (as `Replicated::NAME` already is) and no code spells the
   string — so a rename is one line, and stage 132's is the last big one.
10. **The rule reaches every public type, not only components** (stage
    173b): a 2D type whose twin exists — the same role, public, in any
    engine library crate — is suffixed on both sides — `JointKind2D`/`JointKind3D`,
    `JointImpulses2D`, `ContactPoint2D`, `Touching2D`, physics2d's
    `query2d` module beside physics3d's `query3d`, `Shot2D`/`Shot3D`,
    and render's `Lighting2D`/`Lighting3D`, `SkinVertex2D`/`SkinVertex3D`
    and `MeshDraw2D`/`MeshDraw3D`. A pass's own vocabulary with no
    same-named twin keeps its name: render's 2D `PointLight` (the 3D pass
    has `PunctualLight`, spots included; scene's `PointLight3D` is a
    component, another role, whose 2D twin is `PointLight2D`),
    `render3d::DirectionalLight` and `render3d::Fog` (3D types with no 2D
    counterpart); so does what both dimensions share, the camera's
    `Viewport` (the editor's `Viewport3D` is not public API, and another
    concept). Each judgement is in
    [173b](173b-from-0-6-a-patch-keeps-the-api.md)'s table. None is a key
    a file stores, so none has a migration row.

Every Rust alias below was `#[deprecated]` for 0.5 only and **removed in
0.6** (stage 173a): code on a 0.4 name no longer compiles. The scene keys
and clip properties are data, not API: a 0.4 file still loads, renamed as
it is read.

| 0.4 | 0.5 | Migration |
| --- | --- | --- |
| `Transform` | `Transform2D` | scene key renamed; Rust alias for 0.5, removed in 0.6 |
| `Camera` (scene) | `Camera2D` | scene key renamed; alias removed in 0.6 |
| `Camera2D` (render) | `View2D` | Rust only, no alias |
| `Vertex`, `Mesh` (render) | `Vertex2D`, `Mesh2D` | Rust only; aliases removed in 0.6 |
| `Sprite` | `Sprite2D` | scene key renamed; alias removed in 0.6 |
| `RigidBody`, `Collider` | `RigidBody2D`, `Collider2D` | scene keys renamed; aliases removed in 0.6 |
| `WorldTransforms`, `world_matrix`, `world_transform`, `set_world_transform`, `parent_matrix` | `WorldTransforms2D`, `…_2d` | Rust only; aliases removed in 0.6 |
| `Property::{Translation, Rotation, Scale}` | `Translation2D`, `Rotation2D`, `Scale2D` | `#[serde(alias)]` on the variants (data: kept) |
| `Property::{LightColor, LightIntensity, LightRadius}` | `PointLight2DColor`, `…Intensity`, `…Radius` | `#[serde(alias)]` (data: kept) |
| `CharacterContact` | `CharacterContact2D` (stage 152) | Rust only; alias removed in 0.6 |
| `JointBroken` | `JointBroken2D` (stage 153) | Rust only; alias removed in 0.6 |
| `voltra-physics` | `fanalor-physics2d` (stage 148, after the project's rename) | crate rename, move-only commit; no alias |
| `PhysicsWorld`, `CollisionEvent`, `Contact`, `RayHit`, `ShapeHit`, `PoseHistory`, `Rewound`, `Slide` (physics) | the same with `2D` (stage 148) | Rust only; aliases removed in 0.6 |
| `TwoBoneIk`, `IkProblem` | `TwoBoneIk2D`, `IkProblem2D` (0.6, stage 176: `TwoBoneIk3D` landed) | scene key renamed by format version 3; no Rust alias |
| `ParticleEmitter`, `EmitShape`, `Particle`, `Particles` | the same with `2D` (0.7, stage 192a: `ParticleEmitter3D` landed in 192b) | scene key renamed by format version 4; no Rust alias |

The 0.6 renames (stage 173b), Rust only, with no alias — 0.6.0 breaks
API by design, and the `**Breaking**` entries of
0.6.0's changelog (`changelog/0.x/0.6/0.6.0.md`, under Changed) name
each:

| 0.5 | 0.6 |
| --- | --- |
| `JointKind`, `JointImpulses` (scene) | `JointKind2D`, `JointImpulses2D` |
| `ContactPoint`, `Touching`, `query` (physics2d; core's `query` re-export) | `ContactPoint2D`, `Touching2D`, `query2d` |
| `Shot` (scene's camera) | `Shot2D` |
| `Lighting`, `SkinVertex`, `MeshDraw` (render) | `Lighting2D`, `SkinVertex2D`, `MeshDraw2D` |

## The migration: format versions 2 to 4

**Built (stage 132).** Stage 132 bumped the scene format (`format::VERSION`) from 1 to 2. Version 2
is version 1 with the components renamed; nothing else changes.

- **The loader migrates, the writer writes the current version.** A
  `format/migrate.rs` table maps each older version to the renames that
  reach the next; a v1 file is renamed in memory — record keys **and every
  place a component name is a value**: `PrefabPart::overridden`, a
  variant's overrides — then read as v2. Old files keep loading in every
  later release; a file newer than the build is refused, as in 0.4.
- **Nothing is rewritten behind the author's back.** Opening a v1 scene in
  the editor loads it and says once in the Console that the next save
  writes version 2; it does not mark the scene dirty. `cargo xtask migrate
  [folder] [--check]` rewrites every scene, prefab and clip under a folder
  through the engine's own loader and writer, so the output is
  byte-identical to an editor save; `--check` lists what is out of date and
  fails, which CI runs over `assets/` and `games/`.
- **Rust callers** got `#[deprecated]` type aliases (`pub type Transform =
  Transform2D;`) for 0.5 only, so an out-of-tree game compiled with
  warnings and was told the new name; they were **removed in 0.6**
  (stage 173a), with the two tests that pinned them. The loader's renames
  (`format/migrate.rs`, version 1 → 2) are data, not API, and stay:
  `OLDEST` is still 1.
- A v1 fixture is kept under `crates/fanalor-scene/tests/fixtures/` so "old
  files still load" is pinned rather than remembered.
- **Version 3** (0.6, stage 176) is version 2 with `TwoBoneIk` renamed
  `TwoBoneIk2D`, its 3D twin having landed: one more `RENAMES` row
  (`(2, [("TwoBoneIk", "TwoBoneIk2D")])`), not a new mechanism. Every
  shipped scene and prefab was written as version 3 by `cargo xtask
  migrate`; the v1 and v2 fixtures stay, each with its v3 twin, and a v2
  2D limb is pinned loading as `TwoBoneIk2D`.
- **Version 4** (0.7, stage 192a) is version 3 with `ParticleEmitter`
  renamed `ParticleEmitter2D`, before its 3D twin lands in 192b, the same
  way: the row `(3, [("ParticleEmitter", "ParticleEmitter2D")])`, a v4 twin
  of every older fixture, and a v3 emitter pinned loading as
  `ParticleEmitter2D`.

## Where settings live

- **`default.render.ron`** at the asset root, beside `default.input.ron`,
  `default.layers.ron` and `default.buses.ron`, read by the engine by the
  same convention and edited as text in Project Settings: `msaa`, the
  surfaces' `anisotropy` (stage 188), the
  shadow map's `shadow_resolution` (stage 140; cascades and distance are
  the light's own, `Shadows3D`), how many `lamp_shadow_tiles` the point and
  spot lights may cast through (190), the `decal_limit` of those a game leaves
  as it runs (191), the `ambient_occlusion` — whether, how far, how strong
  (193) —, the `quality`: the most of these the player's medium and low
  levels draw, high being the rest of the file (194), the image-based-light
  cube's
  `radiance_size` (141), `light_units: Simple | Physical` (142),
  `physics_interpolation` (150). Missing means defaults.
- **The level a player picked** is `Settings::quality`, in the options file in
  their own folder with the display and the volumes, and `tick.graphics` while
  the game runs; the platform's until then. Never in the project (194).
- **`editor.ron`** beside a game's `build.ron`: the editor's project-level
  defaults — `(version: 1, default_view: D3)`, `D2 | D3`, for a scene with
  no remembered view and no 3D content (stage 145). Not in `build.ron`,
  whose `Manifest` is what a *build* is told. The view each scene was last
  shown in is per-user editor state, not committed:
  `.fanalor/editor-state.ron` beside `build.ron`, git-ignored.

## Crate boundaries

No new crate per dimension where the boundary is not real. The rule stays
"a crate per responsibility", and "draws 3D" is not a responsibility apart
from "draws": the 3D pass needs the device, the targets, the render graph,
the texture pool, bloom and the material compiler the 2D pass already owns,
and `wgpu` may only be named by `fanalor-render`. Likewise 3D components must
be in `fanalor-scene` for the reason 2D physics components are: the registry
that makes a scene file complete lives there.

| Crate | Gains in 0.5 | Stages |
| --- | --- | --- |
| `fanalor-scene` | `Transform3D`, `WorldTransforms3D`, `Placement`, `Camera3D`, `MeshInstance3D`, `Sprite3D`, `DirectionalLight3D`, `PointLight3D`, `SpotLight3D`, `Environment3D`, `RigidBody3D`, `Collider3D`, `CharacterBody3D`, `Joint3D`, `CameraFollow3D`, `Skin3D`, `UiFollow`; the draw list a 3D view turns the world into (`draw3d/`, the twin of `batch/`); model instancing (`model/`) | 133–157 |
| `fanalor-render` | `render3d/`: `View3D`, `Vertex3D`, `Mesh3D` (GPU buffers), the depth pass, the PBR shader and its composer, lights, shadow maps, environment and image-based light, exposure, the ID pass for picking, 3D skinning. No 2D file moves | 135–155 |
| `fanalor-assets` | `Meshes` (built-in primitives and glTF meshes under handles), `Models` (resolving a glTF's buffers and images through the asset funnel; its images an optional sink, 166), surface materials in the existing `Materials`, environment maps | 135–144, 166 |
| **`fanalor-gltf`** (new) | Parses `.gltf`/`.glb` bytes it is handed into engine-neutral data — meshes as arrays, materials as numbers and image references, the node tree, skins, animation channels. No file system, no GPU, no ECS. **Only crate that names `gltf` and `bevy_mikktspace`** | 143 |
| **`fanalor-physics3d`** (new) | Bodies, colliders, the solver, sleeping, events, queries, CCD, characters, joints, rewind — over `parry3d` geometry. **Only crate that names `parry3d`** | 148–156 |
| `voltra-physics` (0.4) → **`fanalor-physics2d`** | Renamed when its twin was created; its game-facing types carry `2D` (deprecated aliases for 0.5), and what 3D shares moved to `fanalor-scene`: `Touch`, `SleepParams`, `QueryFilter` (re-exported where they were) | 148, 149, 152 |
| `fanalor-audio` | `spatial3d.rs`: the pan around a listener's head, the same attenuation curve | 158 |
| `fanalor-replication` | Interest over either dimension and `InterestPoint` (134); the `Transform3D` wire form (156); prediction over either transform (134) | 134, 156 |
| `fanalor-editor` | The 3D view (`view3d/`), its camera, ID-pass picking, 3D gizmos | 145–147 |
| `fanalor-core` | Both physics worlds in the fixed tick; fixed-step pose interpolation; raw mouse motion, cursor grab and pointer lock; 3D shots in the frame; audio and replication wiring; one-shots at an entity (`TickAudio::play_at`); headless GPU timing | 136, 148–151, 156, 158, 160 |
| `xtask` | `migrate`, `new-game --3d` | 132, 159 |

Rejected: **`fanalor-render3d` / `fanalor-scene3d` crates**. The first would
have to name `wgpu` (breaking the one-crate rule) or reach every 2D-pass
resource through a public API built for one caller; the second would split
the registry and reintroduce the "a caller forgets a `register` and a save
silently drops data" failure the physics decision already refused.

```
  fanalor-editor   fanalor-player   fanalor-server   games/*
         └──────────────┬───────────────┘
                 fanalor-core (winit)
        ┌──────────────┼────────────────────┐
fanalor-physics2d  fanalor-physics3d (parry3d)  fanalor-replication
        └──────────────┼────────────────────┘
                 fanalor-scene ── components of both dimensions, draw lists
           ┌───────────┴───────────┐
       fanalor-ecs            fanalor-assets ── fanalor-gltf (gltf, bevy_mikktspace)
                         ┌──────────┴──────────┐
                  fanalor-render (wgpu)   fanalor-audio (cpal, symphonia)
```

## One frame, both worlds

**Built (stage 136)**, as below, with three differences recorded in *2D
and 3D cameras draw one frame by priority*: a `Camera2D` has no `clear`
yet, so a 2D camera over a 3D one is always an overlay; a glow over an
overlay's transparent pixels is left out; and two cameras of different
dimensions into one render texture replace rather than overlay each
other. Exposure is `Camera3D::exposure` since stage 142, `post.exposure` a
multiplier on top.

```
texture shots (CameraTarget), a producer before every shot that samples it
screen shots, by priority; at equal priority 3D before 2D:
  a 3D shot   depth (Depth32Float), MSAA, HDR Rgba16Float
              → bloom → exposure → tonemap → grade → picture (sRGB)
  a 2D shot   painter's order, light map, grade → picture (sRGB)
  either clears transparent when an earlier shot of the other dimension
  overlaps its viewport: it is an overlay
composite: pictures in that order, premultiplied alpha over, into the output
HUD (UiRect …) once, over everything
```

- **Priority is the order**, as stage 84 made it; the only new key is a
  tie-break, 3D before 2D at equal priority. With every camera at the
  default priority 0, the 3D world is the backdrop and 2D draws over it —
  and a game that wants a 3D character preview over a 2D menu gives that
  camera a higher priority. A hard "all 3D first" rule would make that
  impossible.
- **Overlay or framing.** A shot whose viewport an earlier shot of the
  *other* dimension overlaps (in any part) is an overlay — Unity's overlay
  camera, Godot's canvas over its world — and clears transparent. Stage
  84's pruning stays **per dimension**: a 2D screen camera wholly under a
  later full-screen 2D camera is still left out (several framings of one
  world, the highest wins), and the same holds 3D under 3D. A 3D shot is
  never pruned by a 2D one or the reverse. `clear: Color` forces a camera
  opaque.
- **Texture shots** are ordered producer before consumer: a shot whose
  world shows a render texture draws after the shot that fills it (2D on
  a 3D surface, a 3D minimap in a 2D HUD). A cycle draws the consumer with
  last frame's picture and is warned once. Built for 2D consumers in
  stage 136 and for 3D ones in stage 157: a 3D camera waits for the
  textures its sprites and its meshes' materials show.
- **An overlay is graded straight, not premultiplied.** Sprites blend with
  `ALPHA_BLENDING`, so a 2D layer drawn into a transparent target comes
  out premultiplied, and the grade (contrast about mid grey, saturation)
  on premultiplied colour would halo every soft edge. The overlay path
  unpremultiplies, grades, and premultiplies again; pinned at an alpha-0.5
  edge.
- **HDR is 3D's.** The 3D target is `Rgba16Float`, linear; exposure and
  the tonemap (AgX by default; `None`/`Reinhard`/`Aces`) run in the 3D
  shot's post pass, before the existing grade, and write the same sRGB
  picture a 2D shot writes. After that a 3D picture and a 2D one are the
  same kind of thing, which is what lets the composite, the editor viewport
  and render textures stay as they are. A 3D overlay's background is
  transparent and its alpha passes through the tonemap.
- **Colour space** follows the rules under "egui for the editor UI": the
  picture is an sRGB target, blending happens in linear inside it, and
  egui samples it through the raw view. The tonemap pass is pinned by a
  headless readback like `headless_post.rs`: one conversion each way.
- **The editor** draws its scene view in the view's dimension only (the 2D
  view shows 2D entities, the 3D view 3D ones, Godot's two tabs); the game
  preview and play mode draw the full composite.

## The 3D pass

**Built (stage 135)**: the depth target, the precision split, instancing
with the layout pinned, CPU culling and the built-in meshes, drawn unlit
by a lone 3D camera — see *A 3D camera draws meshes through a reversed-Z
depth pass*; **stage 136** the HDR target, MSAA and the frame shared with
2D — see *2D and 3D cameras draw one frame by priority*; **stage 137**
materials, alpha modes, the draw order and alpha to coverage — see *A mesh
draws through a standard surface material*; **stage 139** the per-object
light list — see *A view's lights are one array*.

- **Depth**: `Depth32Float`, **reversed-Z** (`CompareFunction::GreaterEqual`,
  cleared to 0), an infinite far plane by default (`far: None`), Bevy's
  choice. wgpu 30's `DepthStencilState` takes `depth_write_enabled:
  Option<bool>` and `depth_compare: Option<CompareFunction>` (vendored
  source; see the API notes).
- **The precision gain is native and WebGPU only.** On the GL backend
  (WebGL2 included) wgpu-hal always sets naga's `ADJUST_COORDINATE_SPACE`,
  which writes `gl_Position.z = z * 2 - w` and has no clip control, so the
  depth is remapped to GL's `[-1, 1]` and reversed-Z's even spread is lost:
  the error grows as about ULP(1)·d²/near (some 3 mm at 50 m, some 30 cm
  at 500 m with the 0.1 m near plane). Reversed-Z is still *correct*
  there — the comparison is unchanged — only less precise. Recorded in the
  API notes and `docs/WEB.md`; far scenes on WebGL2 raise `near`.
- **Forward, one pass**: opaque and alpha-mask draws front to back, grouped
  by pipeline → material → mesh; alpha-blended draws after, back to front
  by view depth, depth-tested and not written. With ambient occlusion on,
  the opaque and the cut out are drawn once more first, into a depth of
  their own of one sample (193); the main pass clears its own all the same.
  No depth prepass for overdraw's sake until a measured scene asks for one.
- **Instanced**: every `MeshInstance3D` sharing a mesh and a material in a
  run is one draw. Per instance: the model matrix as an affine `3×vec4`,
  its normal matrix `3×vec4`, a tint `vec4`, and the draw's light list as
  one `Uint32x3`: 8 `u8` point and spot light indices in two words, the
  directional lights' bits and `RECEIVES_SHADOWS` in the third. **The vertex-attribute budget**
  (WebGL2: 16 attributes, 255-byte stride, 15 inter-stage variables) is
  `Vertex3D` 4 + instance 8 + skin 2 = **14**, leaving 2. A skinned mesh
  binds its own joint palette, so skinned meshes do not share an instanced
  draw. **Built (stage 155)**: the skin is a second vertex stream
  (`Uint16x4` joints, `Unorm16x4` weights), the palette 256 joints as
  3 × 4 matrices (12 288 bytes) at a dynamic offset into one uniform
  buffer in group 2, and a skinned instance is culled by its posed
  joints' boxes. Its joints are found by path once and kept until its
  skin or the hierarchy changes (0.6.2, #250; decision 155).
- **Surface textures have levels** (stage 188, decision 188), made on the
  CPU off the frame for what each slot reads the picture as — colour in
  linear light, a normal map, data, a cut-out keeping its coverage — and
  sampled linearly between them with an anisotropy of 4
  (`default.render.ron`). The same `Texture` shows 2D its level 0 alone.
- **Particles** (**built, stage 192b**, 0.7): a `ParticleEmitter3D`'s quads
  are placed on the CPU for the view and drawn in one instanced draw an
  emitter, through pipelines of their own — 64 bytes and six attributes an
  instance, no vertex buffer else — put among the blended draws by the
  middle of its particles. Alpha or additive, fogged as a surface is, the
  sun's and the ambient's light as nine coefficients.
- **Decals** (**built, stage 191**, 0.7): a `Decal3D`'s box paints the opaque
  and masked surfaces in it, in the lit shader between `surface()` and the
  light. A view lays at most 64, from one uniform block; an instance names
  the set of at most sixteen it takes in bits it had spare. Their pictures
  share one atlas.
- **MSAA 4×** on the 3D target by default (`default.render.ron`; 1 turns it
  off), resolved before the post chain; alpha-mask materials use alpha to
  coverage when MSAA is on. The 2D pass is unchanged.
- **Culling** on the CPU: each instance's world bounds against the view
  frustum, over `fanalor-jobs` when the list is long — the batch's model.
- **Meshes** are `Mesh3D` GPU buffers under `fanalor-assets` handles:
  built-in primitives (`builtin:cube`, `sphere`, `plane`, `capsule`,
  `cylinder`), glTF primitives (`models/crate.glb#Mesh0/Primitive0`). A
  missing mesh draws a magenta cube and is warned once — the asset rule
  "a bad name draws magenta".

## Materials

**Built (stage 137)** for the standard block, the format's `domain`, the
pipeline bank's alpha, sides and winding, and the main pass — see *A mesh
draws through a standard surface material, lit by one sun and an
ambient*. **Built (stage 138)** for custom surfaces — the composer, the
bank's shader revision and vertex layout, the four custom textures, and
the depth-only cut-out entry the shadow and ID passes bind — see *A
surface material may write its own `surface()`, composed around the
engine's vertex stage and lighting*. The shadow and ID passes themselves
are 140's and 146's (both built).

**One `.material.ron` format with a `domain`**, as Godot has one shader
language with `shader_type canvas_item` and `shader_type spatial`. `domain:
Sprite` is stage 83's material, and the default (every existing file
loads); `domain: Surface` is a 3D material.

- **Standard** (`standard: (...)`): glTF 2.0's metallic-roughness inputs —
  base colour and texture, metallic, roughness, their texture (G roughness,
  B metallic), normal map and scale, occlusion and strength, emissive
  colour, texture and strength, `alpha: Opaque | Mask(cutoff) | Blend`,
  `double_sided`, `unlit` (`KHR_materials_unlit`), and `uv_transform`
  (offset, scale, rotation: `KHR_texture_transform`). Lit by Filament's
  BRDF. A glTF material maps onto it one to one, so an imported model looks
  as its author's tool showed it.
- **Custom** (`shader: "materials/x.wgsl"`): the file defines `fn
  surface(in: SurfaceInput) -> Surface`, returning the standard's inputs
  (base colour, metallic, roughness, normal, emissive, occlusion, alpha);
  the engine composes the vertex stage, the lighting and the uniforms
  around it, exactly as stage 83 composes a sprite material. It may start
  from `standard_surface(in)` — the file's `standard` block evaluated — and
  change what it wants (Bevy's `ExtendedMaterial`, Godot's spatial shader
  writing `ALBEDO`). `lighting: Unlit` skips the lighting. Uniforms by
  stage 83's rules, plus up to four named textures, each a picture or several in
  layers (stage 189; eight pictures in 0.6.4 to 0.6, d169). Checked with naga when
  the material loads; a broken one draws the standard material and shows
  its error in the inspector.
- **Every pass runs the material.** `MaterialBank` compiles a pipeline per
  (revision, alpha mode, double-sided, vertex layout — plain or skinned —,
  pass — main, shadow, ID —, target format, MSAA). A masked material's
  shadow and ID variants run `surface()` for its alpha, so a cut-out leaf
  casts and picks as it is drawn.
- **A material may move its vertices** (0.6.2, d164, issue #259): beside
  `surface()` its `.wgsl` may define `fn vertex_offset(in: VertexInput)
  -> vec3<f32>`, an offset in the world in metres, added after the model
  (and the skin) places the vertex — in the one `vertex_out` every pass's
  vertex stage runs, so the colour, the shadow cascades and the ID pass
  move it alike; a material without it adds an exact 0 and draws the
  same bytes. Normals are left as they were. Its `vertex_offset_max`
  uniform grows each instance's world box for the view's and the
  cascades' culling (Unreal's World Position Offset and its maximum
  displacement). All of group 1 — the standard block, the material's,
  every texture and the sampler — is visible to the vertex stage; a hook
  reading group 0's lights or sky is refused at its line.
- **A render texture is an image** (stage 157): a surface material may
  name a `.rendertexture.ron` as any of its textures, and shows the
  picture the camera drawing into it made earlier in the frame; a camera
  leaves out the meshes whose material samples its own texture ("2.5D
  bridges").
- **Fragment textures** stay inside WebGL2's 16: five standard, the shadow
  array, the specular cube and the BRDF table, a material's own four, each
  of which may hold layers (stage 189, decision 189), the decals' atlas
  (stage 191) and the ambient occlusion (stage 193): 14 in all. Two are
  free for what the lit stage gains.
- Rejected: a separate `.material3d.ron` (two asset kinds a user must tell
  apart in the browser, two loaders), a shader graph (as in stage 83), and
  materials writing the whole vertex stage (Bevy's `vertex_shader`):
  skinning, instancing and each pass's projection stay the engine's, and
  a material moves a vertex only by `vertex_offset()`'s offset (d164).

## Lights, shadows and the environment

**Built (stage 137)**: one `DirectionalLight3D` (`color`, `energy`) a
view, `Environment3D`'s `ambient`, and `energy` stored as below — see *A
mesh draws through a standard surface material, lit by one sun and an
ambient*. **Built (stage 139)**: the three lights with layers, the
forward per-object list, the background's colour and gradient sky, the
ambient energy and the fog — see *A view's lights are one array; each
instance is lit by the eight that matter most to it*. **Built (stage
140)**: one directional light's shadows, cascaded — see *One sun a view
casts shadows, through cascades fitted to spheres and snapped to
texels*. **Built (stage 141)**: the HDR panorama sky and image-based
light — see *A sky lights by nine harmonics and a cube prefiltered per
roughness, made when its panorama loads*. **Built (stage 142)**: the
light units and the exposure, as below — see *Light is authored in simple
or physical units, and a 3D camera is exposed by EV100, fixed or adapted
on the GPU*, which also decides a sky's units.

- **`DirectionalLight3D`, `PointLight3D`, `SpotLight3D`**: colour,
  `energy`, range, a spot's inner and outer cone angles, layers.
- **Light units: one stored value, two authoring views.** A light stores
  `energy`. The engine's lighting is Filament's photometric model, and
  `energy` is the light's photometric quantity divided by one constant,
  **K = 1.2 · 2¹⁵ ≈ 39 322**, the scene-referred value an EV100 15 exposure
  maps to 1.0: a directional light's illuminance is `energy · K` lux, a
  point or spot light's intensity `energy · K` candela (lumens `4π` times
  that for a point, `π` times for a spot, Filament's decoupled spot), a
  sky's or an emissive surface's luminance `energy · K` nits.
  - **`light_units: Simple`** (the default, `default.render.ron`): the
    inspector edits `energy`, Godot's unitless default — 1.0 is a usable
    light — and exposure is fixed at EV100 15, so there is nothing to tune.
  - **`light_units: Physical`** (Godot 4's "physical light units"): the
    inspector shows and accepts lux, lumens or candela, and nits,
    converting through K, and `Camera3D::exposure` becomes active.
  - **Switching never rewrites a light or a material.** The file holds the
    same number either way, and Physical's default exposure is EV100 15,
    so a scene looks identical the moment it is switched; it changes only
    when the author changes the exposure. The glTF importer converts
    `KHR_lights_punctual`'s candela and lux through K.
- **Exposure** (`Camera3D::exposure`, read in Physical): `Manual { ev100 }`
  or `Auto { min_ev100, max_ev100, compensation, speed_up, speed_down }` —
  the scene's log-average luminance, centre-weighted, by a fragment
  downsample chain to 1×1 (the bloom chain's machinery; WebGL2 has no
  compute), adapted over time on the GPU in a pair of 1×1 targets, read by
  the tonemap without a CPU readback. Auto is in because the scenes that
  need physical units — indoors to daylight — are the ones a fixed exposure
  cannot serve. A histogram with percentile clipping (Unreal, Bevy) needs
  compute and is **Not yet**.
- **Forward with a per-object light list.** The frame's lights go into one
  uniform array (up to 4 directional and 128 point/spot at ≤ 64 bytes each,
  with the cascades and the SH ambient inside one 16 KiB block — WebGL2's
  limit); each instance is given its 8 most important point/spot lights by
  the CPU, Godot's Mobile/Compatibility model. Chosen because WebGL2 has no
  storage buffers (`max_storage_buffers_per_shader_stage: 0`), which a
  clustered light grid needs. Clustered forward is **Not yet**: when a
  measured scene needs more than 8 lights on one mesh, it is added for
  WebGPU/native with this as the WebGL2 path; the light array's layout is
  the one a cluster lookup would index.
- **Shadows: one directional light, cascaded** (1–4 cascades, default 3,
  2048² each in a `Depth32Float` array), split by Unity's and Godot's
  practical blend of logarithmic and uniform, stabilised by fitting each
  cascade to a bounding sphere and snapping it to texels so it does not
  shimmer as the camera moves, filtered by a comparison sampler with PCF,
  biased by slope and normal offset. Casters behind the near plane are
  clamped in the vertex stage ("pancaking") rather than through
  `unclipped_depth`, which needs `DEPTH_CLIP_CONTROL`, absent on WebGL2.
- **Spot and point shadows** (built in 190): one more layer of the same
  array, cut in sixteen tiles — one a spot, six a point, a cube's faces —
  for the lights largest on screen, each tile drawn again only when what
  it holds would change ("Point and spot lights cast through tiles").
- **Ambient occlusion** (built in 193): made at half the view's size from
  the depth drawn first, and read into the ambient's and the sky's light
  alone — not the sun's, the lamps' nor an emission — times the material's
  own occlusion ("Corners darken by the depth drawn first").
- **`Environment3D`** (on the camera or one world entity, Godot's
  `WorldEnvironment`): background (colour, a gradient sky, or an HDR
  panorama), ambient light (a colour or taken from the sky), distance and
  height fog. With a panorama it also lights: a diffuse irradiance as nine
  spherical-harmonic coefficients (CPU, from a downsampled copy) and a
  prefiltered specular cube with a split-sum BRDF table (GPU, fragment
  passes from a separate source texture into a separate target cube —
  WebGL2 has no compute, and GL cannot sample a texture it draws into),
  made once per load and on hot reload. A panorama larger than the
  adapter's `max_texture_dimension_2d` (2048 guaranteed on WebGL2) is
  downsampled first. Without image-based light, metals render black, which
  is the first thing a user would see on an imported model.

## Models: glTF

**Built (stage 143)** for parsing and assets — the crate, the refusals,
`Models` and the sub-asset paths, meshes into `Meshes`, materials as
surface materials, images through `Textures`, hot reload — see *A glTF
file is parsed from bytes, refused whole or stored as parts under
sub-asset paths*. **Built (stage 144)** for the scene half — the node
tree as a prefab, instances following re-imports, import settings, the
browser's thumbnail and Instantiate — see *A model is a prefab its file
generates, its records named by node paths*. **Built (stage 154)** for
animations — clips read out of the file by path, cubic curves cut into
linear keys within 10⁻⁴ — see *A model's animations are clips read out of
its file, a cubic curve cut into linear keys within a tolerance*.
**Built (stage 155)** for skins — `JOINTS_0`/`WEIGHTS_0` and inverse
binds imported, `Skin3D` naming the joint entities by path from the
model's root — see *A skinned mesh is bent by joint entities named by
path, through a palette of 256 joints*. **Built (stage 166, 0.5.1)**
for a world with no device — its meshes and materials load, only for
the models mesh colliders name, its images wait for a renderer and leave
the meshes alone when one arrives — see *A model loads without a device;
its images wait for one*. **Built (stage 174, 0.6)** for colliders by
node name — Godot's `-col`/`-convcol`/`-colonly`/`-convcolonly` in any
case (Blender's `.001` kept), Unreal's `UCX_`/`UBX_`/`USP_`/`UCP_` in any
case at the start (as UE5's Interchange), the fitted shapes sized from the
`POSITION` accessors' declared bounds, the collision-only nodes never
drawn, a render mesh with its own collision meshes taking no
`colliders:` shape, a name a sibling holds left as the file's, clips and
joints finding the renamed entities, `collision_names: false` to read
none — see *A model's collision meshes are named `-col` and `UCX_`*.
**Built (stage 182, 0.6)** for a model's variant — a `.prefab.ron` whose
root is the model's instance, where components are added and Apply
lands, following re-imports — see *A model gets a variant, and a prefab
is edited in its scene*.

- **`fanalor-gltf` parses bytes, `fanalor-assets` fetches them.** `gltf` with
  `default-features = false` and `utils`, `names`, `KHR_lights_punctual`,
  `KHR_materials_unlit`, `KHR_texture_transform`,
  `KHR_materials_emissive_strength` — its default `import` feature reads
  the file system, decodes images with its own `image` and base64 0.13, and
  would bypass the asset root, the web funnel and `Textures`. Documents are
  read with `Gltf::from_slice`; buffers and images are resolved by
  `fanalor-assets` through the one asset funnel; `data:` URIs are decoded in
  house (the workspace `base64`).
- **A model's meshes become `Mesh3D`s, its materials surface materials,
  its images textures** (PNG and JPEG — the workspace `image` gains
  `jpeg`), its node tree entities with `Transform3D` and `MeshInstance3D`,
  its skins `Skin3D`, its animations clips over those entities. Tangents
  missing from a file are generated with `bevy_mikktspace` (no runtime
  dependencies, no `unsafe`; the `mikktspace` crate forces a second, stale
  maths crate and is c2rust output with `unsafe`).
- **What it cannot draw it says.** A file whose `extensionsRequired` names
  an extension we do not read (Draco, meshopt, KTX2/BasisU, WebP) is
  refused with that name. `COLOR_0`, `TEXCOORD_1` and morph targets have
  no place in `Vertex3D`; they are warned once and ignored.
- **A model in a scene is a prefab instance of the file** — Unity's model
  prefab, Godot's imported scene. Dropping it in makes an instance that
  follows the file on re-import, keeping what the instance overrides
  (stage 64's machinery, unchanged). The model's records get ids derived
  from each **node's path** (names from the root, an index only where
  siblings share a name), so a re-export that keeps the tree keeps every
  override; the entities of an instance are `SceneId::derived` from the
  instance root and the record, which are UUID v7 carrying the root's
  timestamp, so they sort among their instance as every derived id does.
  A model is read-only — no Apply, never opened in prefab mode — and its
  **variant** (stage 182; Unity's Prefab Variant of a model prefab,
  Godot's inherited scene) is where it takes what its exporter cannot
  write.
- **Import settings beside the file**: `crate.glb.import.ron` (scale,
  colliders to generate — convex hulls or a static mesh —, whether node
  names make colliders, material overrides by name), Godot's `.import`
  files. Missing means defaults.
  Saving them re-imports the model and re-syncs every instance, as a
  prefab's save does.
- **Untrusted input.** A buffer URI may name only a file under the asset
  root (no `..`, no scheme other than `data:`), counts and indices are
  checked against their buffers before use, and sizes are capped; a model
  that fails a check is refused with the reason, never partly spawned.

## Physics: `parry3d` geometry, our dynamics

The decision that most needed weighing. Three options:

1. **In-house, as 2D.** Consistent with "writing those in-house is the
   point". But in 3D the narrow phase — GJK/EPA, convex–convex manifolds,
   triangle-mesh contacts with their internal-edge problems, the BVH under
   them — is most of the work and most of the bugs, and it is the part a
   game author cannot see past: a crate that falls through a mesh's seam is
   a broken engine. Godot is the evidence: it wrote its own 3D physics and,
   in 4.6, made Jolt the default for new projects.
2. **`rapier3d`.** High quality and current (0.36). But it is a complete
   engine with its own sets of bodies, colliders, joints and islands —
   the second world the 2D physics decision refused, which must be
   synchronised with ours every step. Its knobs would also differ from
   2D's, so the same scene concept would behave differently by dimension.
3. **`parry3d` for geometry, the dynamics ours** — Avian's shape. Parry is
   a library of shapes and questions about them: contact manifolds with
   feature ids (what warm starting matches on), ray and shape casts, time
   of impact, a BVH. It has no world and no bodies. `fanalor-physics3d`
   owns everything that is engine: bodies stored in place in the `World`,
   integration, the broad phase, the solver (stage 11b's TGS Soft — sub-step,
   relax, restitution — with the same `SolverParams` names), warm starting,
   sleeping islands, events through the same channel, sensors, layers,
   CCD, the character controller, joints, rewind.

**Chosen: 3.** It keeps the part that is the engine's own design in-house
and adopts the part that is numerical geometry, which is where this repo
already draws the line: `rustybuzz` shapes text and `fontdue` rasterises
it, the runs, fallback and layout are ours. The 2D and 3D solvers share a
design and a vocabulary, so tuning learned in one carries to the other.

**Bodies, children and compounds** — **built (stage 149)**, with one
change of name: the rule is `hierarchy::must_be_root` (a 2D body or
collider, or a 3D body), not a widened `takes_part_in_physics`. Decided
here, because glTF models
(143–144) and the sample's characters, crates and doors depend on it.
Before stage 149, `hierarchy::can_parent` refused a physics entity as a
child *and* as a parent (`HierarchyError::PhysicsBody`, through
`takes_part_in_physics`). In 3D that would have forbidden a character with
its model under it, a crate made of several nodes, and every
import-generated collider. So, for 3D:

- **A `RigidBody3D` (or `CharacterBody3D`) is a root.** It may not be
  parented; the solver reads and writes its `Transform3D` as world space,
  as 2D does.
- **Non-physics children of a body follow it** through the hierarchy: a
  model, a skeleton, a light, a camera arm.
- **A `Collider3D` on a body's descendant** (with no other body between)
  **joins that body's compound shape**, its pose relative to the body
  composed from the hierarchy at gather — Unity's, Godot's and Avian's
  rule. Mass and inertia are summed over the compound.
- **A `Collider3D` with no body above it is static**, its world pose
  composed from the hierarchy: a level model's generated mesh colliders
  stay under the level's root. Moving a static collider's ancestor
  teleports it, as moving a static body does.
- `must_be_root` (the renamed `takes_part_in_physics`) names a 2D body, a
  2D collider, a `RigidBody3D` and (152) a `CharacterBody3D`; `can_parent` refuses only those as
  children, and any entity may be a parent. A file that breaks the rule is
  warned about on load and left alone; the step refuses the parented body
  with every collider it has, the one on its own entity included.
- **A `CharacterBody3D` owns the colliders under it** (built, stage 152):
  the owner walk (`colliders/owner.rs`) stops at one as at a
  `RigidBody3D`, so a model under a character is the character's — an
  immovable obstacle to the bodies the step moves, never in its own cast.
- **2D gains the free half**: a 2D body may have non-physics children too
  (they follow; the solver does not care). 2D compound colliders are **Not
  yet** — they touch the 2D solver's gather, which 0.5 did not
  reopen.

**Queries, CCD, characters and the camera rig** — **built (stage 152)**,
each the twin of its 2D decision (decision 152). `query3d::{ray,
shape_cast, overlap}` share 2D's `QueryFilter`, now one type in
`fanalor-scene`; continuous collision widens a fast collider's
speculative margin by its travel and sweeps it against static colliders
after the solve; `CharacterBody3D` is cast and slid by
`move_and_slide` — steps, snaps, slopes, pushes, carried by its floor's
pose — and faces through its model, its capsule never turning;
`CameraFollow3D` orbits on a spring arm (`ArmCast`, `SpringArm`) or sits
at the eyes, turned by look actions read per frame. **A query looks only
at what is near it** (0.6.3, d165, issue #271): the colliders' bounds are
kept in parry's `Bvh` beside their shapes, and each query first measures
again what was written since the last one, so it still answers for the
colliders where they are now, in the order the world stores them. 2D's
queries take the world alone and still walk it. **A mesh collider needs no
step** (0.6.4, d172): the physics holds the meshes' triangles, handed over
before each tick, and a query builds the geometry no step has, so a level's
floor is solid in a world with no body.

**Joints** — **built (stage 153)**, the twin of d087 (decision 153).
`Joint3D` has `Fixed`, `Hinge`, `Ball` (cone and twist), `Prismatic`,
`Distance` (Jolt's `min`/`max`, a spring softening the limits) and
`Mouse`. Axes are in `b`'s space, and one `reference` rotation is what
angles are measured from. The parts (`AngleLimit`, `Motor`, …) are 2D's
scalar types, shared. It is solved in every sub-step with the contacts,
as Box2D v3's joints are: rows and 3×3 blocks, Jolt's swing–twist
angles, and a hinge's or ball's limit, motor and spring solved with the
anchors held (a Schur complement), so a door stops at its stop rather
than bouncing off it. Breaking removes the component and raises
`JointBroken3D` once. Joints link islands and driven ones keep them
awake. The editor has an inspector per kind, gizmos for anchors, axes and
limits, and a play-mode mouse-joint drag in the 3D view
(`query3d::ray`, `query3d::mass`). A world with no joints pays one empty
query.

**Ragdolls** — **built (stage 177a)**, decision 177a. A `Ragdoll3D` on a
model's root describes its bodies as data (Unreal's Physics Asset): one
`RagdollBone3D` per joint — a shape placed in the joint's space, a mass,
a `Ball`, `Hinge` or `Fixed` link to the bone above it. Switched
`active` (Godot's switch), each bone spawns a **part** at the root — the
root rule stands — a dynamic body moving as its joint was drawn moving,
jointed to its parent bone's; after the steps and the pose blend each
joint is written where its part is drawn. A part never touches its
owner's colliders or the body it hangs under (the step and the sweep),
and a character's casts and a camera's arm never see a part, so a
predicted player walks through a ragdoll uncorrected. Parts are left out
of saves, the play snapshot, the hierarchy and replication; switched
off, they go and the clips pose the joints again (a snap). **Made
(stage 177b)**, decision 177b: Create ragdoll reads a skin's skeleton as
authored — a box for the pelvis and the chest, a sphere for the head, a
capsule down every other bone, no two unlinked bodies overlapping, a
45°/30° ball between each and the bone above at the joint's authored
turn.

**Versions and the gate.**

- `parry3d` 0.31 depends on `glamx` 0.3, which needs `glam ^0.33.7`. The
  workspace's `glam = "0.33.3"` is a caret requirement, so the lock simply
  resolves to the newest 0.33: one `glam`, and parry's `Vector` *is*
  `Vec3`. The cost: the workspace's glam is now tied to parry's (glam 0.34
  is out; we move when parry does). parry's `enhanced-determinism` stays
  off — it turns on glam's `scalar-math` for the whole workspace.
- **Revisit** if stage 148's benchmark gate fails after tuning (in release,
  on the CI runner, 60 Hz with default `SolverParams`): a ten-box stack
  must keep its top box within 1 cm and 1° of where it settled after 10 s,
  and a 1000-body pile must step in under 4 ms median. Then `rapier3d`
  becomes the fallback *behind the same components* (`RigidBody3D`,
  `Collider3D` live in `fanalor-scene` and do not change), the user decides,
  and this entry records why. **Measured at stages 148 and 149: both
  pass** on the development machine — at 149, release, alternating runs
  on the shared build machine, the pile at 3.42–3.46 ms median against
  148's tree's 3.30–3.43 ms (sleep off; a cold first run of each was near
  4 ms). CI's `physics3d-gate` job times it on the runner, and that is the
  number that counts — see *3D bodies step through parry's manifolds and
  our TGS Soft* and decision 149. At 152 a single run right after the
  release build, on a loaded machine, read 4.48 ms; alternating runs of
  151's tree and 152's then read 3.51–3.76 and 3.61–3.94 ms. Continuous
  collision is not free: the review measured it at +0.10–0.17 ms (3–4 %)
  on steps with a fast body and +0.03–0.05 ms (~1 %) without; after its
  fix, in-process A/B on the pile reads about +0.03 ms on steps with a
  fast body and at most +0.03 ms without (decision 152, *Measured*).
- The two physics worlds never interact. Both step in core's fixed tick,
  2D then 3D; the 3D world steps while it has bodies or a pair still
  touching, so the last body despawned still ends what it touched.

## Fixed-step pose interpolation, both dimensions

**Built** (stage 150) — see *A body is drawn between its last two ticks,
and its transform keeps the tick* under Decisions; the `--3d` template
turns the setting on (stage 159, *A 3D game is the same crate from 3D
defaults*). Stage 152 moved the camera rigs
of both dimensions after the blend, so `CameraFollow2D` and
`CameraFollow3D` aim at the target as drawn this frame, and made a
`CharacterBody3D` interpolated as a `CharacterBody2D` is. Two things the build settled: the blend holds only while
the transform is still the one the last step left (anything that writes
it since is drawn where it wrote), and `InterpolatedPose` is one mark for
both dimensions, as `Sensor` is.

Bodies move in core's fixed tick and are drawn at their last tick's pose,
so at a display rate that is not a multiple of the tick a followed body
judders without it — in 2D as in 0.4, and worse under a third-person 3D
camera.
`physics_interpolation` (`default.render.ron`, off by default, on in the
`--3d` template) draws every body, character and `InterpolatedPose`-marked
entity at its pose blended between the last two ticks by the frame's
leftover fraction — Godot 4.3's physics interpolation, Unity's
`Rigidbody.interpolation`. The blend is a draw-time override fed into
`WorldTransforms2D`/`3D`, never a write to the component, so game code,
physics and the network read the true pose; children follow because they
compose from the blended root. `reset_interpolation(entity)` (Godot's
`reset_physics_interpolation`) makes a teleport not slide. Camera rigs
read the drawn pose.

## Mouse look

**Built** (stage 151): all of it — see *Mouse look is a rate beside the
stick, and a held cursor is a request the focus can take back* under
Decisions. The binding is `MouseMotion { axis, direction, scale }`, its
value a rate in a stick's unit; `Locked` falls back to `Confined` on X11.

A 3D game needs it, and 0.4's `Input` could not give it:
`Input::mouse_delta` is made from cursor positions, so it stops at the
screen edge, `Binding` had no mouse-motion variant, and nothing grabbed or
hid the cursor. So `fanalor-core` gained (stage 151, before characters and
camera rigs):
`DeviceEvent::MouseMotion` deltas as a raw motion; a mouse-axis binding
(`MouseMotion { axis, scale }`) the action map can bind look actions to,
beside the right stick; cursor grab (`Locked`, falling back to `Confined`
where a platform has no lock) and visibility through `fanalor-core`, the
only crate that names `winit`; web pointer lock, which the browser grants
only during a user gesture — asked for at the end of a frame that saw one,
as fullscreen is. The grab is released on focus loss and, in the editor's
play mode, on Esc, so a playing game can never trap the editor's cursor.

On a phone (stage 170b) the `--3d` template looks by a finger dragged on
the right half, `TouchDrag` (stage 170a) bound to the rig's own look
actions after the stick — a rate in the stick's unit, as the mouse's —
and jumps by a button inside that half, which owns the finger on it.

## The editor in 3D

**Built** (stage 145): the switch, navigation, the grid and the preview
sun and sky — the first three bullets — see *The editor's 3D view is a
pivot, a turn and a distance, drawn through no entity* under Decisions.
**Built** (stage 146): picking, the marquee, the drop and the selection
outline — the "Picking" bullet — see *The 3D view picks through an ID
pass, read back a frame later, and boxes on the CPU*.
**Built** (stage 147): the gizmos, the overlays and the camera inset —
see *The 3D gizmo is the 2D one's screen-space handles, laid out in
points and dragged in world space*. The surface material inspector's
live lit preview is stage 137's — see *A mesh draws through a standard
surface material*.
**Built** (stage 177b): a ragdoll made and edited from the inspector —
Create ragdoll, a row per bone — and the selected one's bodies drawn
through the collider outlines and its links through the joint gizmos,
from the layout its spawn uses: the "Ragdolls" bullet — see *A ragdoll is
made from its skin in the 3D view*.
**Built** (stage 180): snapping to what is drawn — a Ctrl+Shift drag
of the move gizmo's centre sets the selection on the mesh under the
pointer (turned up along its normal with the snap menu's **Align to
normal**), End drops it straight down onto the mesh below, V held drags
it by its vertex nearest the pointer onto another mesh's — through CPU
rays and box sweeps against the meshes' triangles; an orthographic axis
view's grid stands in that view's plane: the "Navigation" and "Gizmos"
bullets — see *3D snapping lands on what is drawn*.
**Built** (stage 181): the side world — a scene or prefab spawned into a
`World` of its own, resolved through the app's stores and never run —
drawn alone into a target framed by its bounds (a 3D shot, or a 2D view
fitted to its batch) or merged into the 3D view's draw list at a tint
and a placement, drawn as nothing in its pick: the "Side worlds"
bullet — see *A world is drawn on its own, for previews and context*.
**Built** (stage 182): 3D prefab editing — a model's variant, and a
prefab edited in context over the side world — the "Prefabs in 3D"
bullet — see *A model gets a variant, and a prefab is edited in its
scene*.
**Built** (stage 183): the asset browser's thumbnails — a 3D prefab, a
model, a scene or a surface material drawn alone through a side world,
seen from +Z (glTF's front), one a frame, kept on disk by a key over
every file it reads: the "Thumbnails" bullet — see *A thumbnail is drawn
per kind and kept on disk*.

- **One editor; the scene view switches.** A toolbar toggle chooses 2D or
  3D; a scene opens in the view it was last shown in, else in 3D when it
  holds any `Transform3D`, else in `editor.ron`'s `default_view` (Godot
  switches its main tab by the scene's root the same way).
- **Navigation**: right mouse held flies (WASD/QE, the wheel changes speed,
  Shift is faster — Unity and Unreal); middle mouse orbits a pivot,
  Shift + middle pans, the wheel dollies toward the pivot (Godot; Alt + left
  orbits as in Unity); `F` frames the selection, as in 2D; numpad 1/3/7 and
  a clickable axis widget give front/right/top, numpad 5 toggles
  orthographic (Blender and Godot). A grid on the ground plane fades with
  distance; an orthographic front or side view turns it to face the view
  (XY, ZY), as Blender's does (stage 180).
- **A preview sun and sky** light a scene that has no light or
  environment of its own, in the editor only and never saved (Godot 4's
  preview environment), so a model dropped into a new scene is seen lit;
  a toolbar toggle turns them off.
- **Gizmos are hit-tested in screen space**, the 2D decision carried over:
  arrows, plane squares and rings are projected and tested against the
  pixels they are drawn at, with the same grab margin, at a constant screen
  size; an axis seen end-on fades and cannot be grabbed (Unity). Local and
  global space, pivot or centre of the selection, grid and angle snapping
  through stage 85's `snap.rs`. One `Gizmo` still serves the three tools.
  Snapping to what is drawn (stage 180) — Unity's V and Ctrl+Shift
  surface drag, Unreal's End and its rotation to the normal — lands on
  the meshes the view shows, not on colliders, through CPU rays against
  their triangles: what the ID pass picks, read now rather than a frame
  later.
- **Picking is an ID pass**: the 3D view's draw list drawn once more into
  an `Rgba32Uint` target holding the id and the depth's bits (stage 146:
  WebGL2 copies no depth texture and reads integers back only as four
  channels), and the pixels under the cursor read
  back — the entity, and with the depth the world point under it (a drop
  lands on the surface). Unity picks the same way. The 2D decision's
  principle — *one definition used twice*, so a click selects what is
  visible — now means the draw list and not a CPU copy of it: skinned
  meshes, alpha-masked leaves and billboards pick by what they show.
  Marquee selection tests world bounds against the marquee's sub-frustum
  on the CPU. Icons (lights, cameras, sound sources) are screen-space
  handles tested before the ID pass, like gizmo handles.
- **A selected `Camera3D` shows its picture** in an inset of the view
  (Unity's camera preview); a surface material's inspector shows a live
  lit preview of it.
- **Ragdolls** (Godot's Create Physical Skeleton, Unity's Ragdoll Wizard,
  Unreal's Physics Asset): made from the selected skin or model in one
  undo entry, edited bone by bone in the inspector, drawn where they
  would fall while selected; they fall only in play.
- **Side worlds** (Godot's preview world, Unity's in-context stage): a
  scene or prefab spawned into a `World` beside the app's, resolved
  through the same stores, never ticked, stepped, heard or replicated.
  Drawn alone, framed whole, for a thumbnail; or merged into the 3D view
  at a tint and where its instance stands — lit by the view's lights, shadowed with its world, never
  picked or outlined — for the scene around a prefab edited in context.
  Dropped, its entities go and the models only it named are let go.
- **Prefabs in 3D** (Unity's model Prefab Variant and Prefab Mode in
  context; Godot's inherited scene): a model is its exporter's, so
  **Create variant** writes a `.prefab.ron` whose root is the model's
  instance, where colliders, `Pickable`, a ragdoll or IK are added; it
  follows every re-import and takes Apply, the glTF never written.
  **Open in context** opens a 3D instance's prefab with the scene set
  aside drawn around it in a side world at half strength — standing at
  the inverse of the instance's placement, the prefab at the origin,
  the view's camera carried with it — never picked, edited or saved;
  toggled off and on in the prefab bar, dropped by Back.
- **Thumbnails** (Godot's generator per kind): a 3D prefab or model is
  drawn alone through a side world, framed whole from +Z, the face a
  glTF asset is modelled with; a surface material on a sphere, a sky's
  panorama tone-mapped small. 2D and 3D share the cache, the key and the
  one-a-frame budget; only the generator differs, by what the asset
  holds.

## Animation, prefabs and replication over both transforms

Generic from the stages `Transform3D` appeared in (133–134), not
retrofitted:

- **Prefabs** (**built, stage 133**): an instance's placement is its root's transform, whichever
  it is: `Placement`, `From` both transforms. Every place that named
  the root `Transform` takes it — `prefab::spawn`, `sync`, `compare`
  (a root's transform is never an override), `apply` (the file's own root
  transform is kept), `fragment` (a prefab made from a selection is zeroed
  at its root), `variant`, and the replication client's prefab spawn.
  Missing one would let a moved 3D instance root record an override, and
  Apply write a world placement into the prefab.
- **Keyframes** (**built, stage 134**): `Value` gains `Vec3` and `Quat`;
  `Property` gains `Translation3D`, `Rotation3D`, `Scale3D`. A rotation
  mixes the short way
  (`slerp`, the 2D angle rule in its 3D form) in crossfades, blend trees
  and layers; additive layers compose rotations by multiplication.
- **Authoring and imported clips** (**built, stage 154**): the Timeline
  keys a 3D gizmo drag and edits a rotation key as Euler degrees stored as
  a quaternion; `Light3DColor`/`Energy`/`Range` and `MeshColor` are
  properties; a glTF model's animations are clips by sub-asset path over
  its entities by name path, read-only, looping from its import settings
  — see *A model's animations are clips read out of its file, a cubic
  curve cut into linear keys within a tolerance*.
- **Skins** (**built, stage 155**): a joint is an entity, so clips
  move it as they move any entity; `Skin3D` names the joints by path from
  an ancestor a count of parents up, so each prefab copy binds its own —
  see *A skinned mesh is bent by joint entities named by path, through a
  palette of 256 joints*.
- **Interpolation** (**built, stage 134**): `Interpolate for Transform3D`
  (lerp, slerp, lerp) — the trait stage 115 made for exactly this.
  Prediction's error metric is `Placement::distance`, over either
  transform.
- **Interest** (**built, stage 134**): the server's `Place` takes either
  transform. A 2D entity is placed at its (x, y); a 3D entity in the same
  grid at its
  **(x, z)** — the ground plane, Unreal's 2D spatialisation for 3D worlds —
  with the final relevance test a 3D distance, so a tall level costs
  nothing extra and a flying entity is still out of range. A game's
  interest points are `InterestPoint::{D2(Vec2), D3(Vec3)}`; a point sees
  only entities of its own dimension. Until 134 a 3D entity would have no
  place and be relevant to everyone, so this lands with the transform, not
  with the wire form.
- **Wire form** (**built, stage 156**): `Transform3D` travels as
  `Transform3DWire`, registered through `replicate_interpolated_as` — a
  per-type wire form any component can have. Its translation as three
  `f32`s; its rotation as the **smallest three** (Gaffer on Games'
  snapshot compression: drop the largest component, send its index in 2
  bits and the others in 15 bits each — 6 bytes, **≤ 1.5 × 10⁻⁴ rad**
  (0.0086°) of error; worst found **1.498 × 10⁻⁴**, where all four
  components are near ½), canonicalised so
  one rotation is one byte string and an unchanged entity is unchanged in
  the delta; its scale as one `f32` when uniform — 23 bytes where postcard
  took 40. Interpolated copies are inserted decoded, so a rotation rounds
  once. Wire version 6. 16 bits a component (7 bytes, under 10⁻⁴) was not
  worth a byte for a drawn pose. Bounded, bit-packed positions are **Not
  yet**.
- **Lag compensation** (**built, stage 156**) for 3D is
  `fanalor-physics3d`'s pose ring (`PoseHistory3D`) over every
  `Collider3D` on or under a `LagCompensated` entity — a body's compound
  rewound with it, each piece at its world pose — queried by ray, shape
  cast or overlap (`Rewound3D`, `tick.net.rewound_3d`) at the client's
  view time, with stage 128's `max_rewind` bound unchanged and the same
  rewind target as 2D.
- **3D IK** (**built, stage 176**): `TwoBoneIk3D` on a limb's tip (a
  pole for the middle joint, `align_tip`) and `LookAt3D` on a joint that
  turns within a cone, each with a weight; paths from an ancestor, as
  `Skin3D`'s. Solved after the clips, the steps, the pose blend, stage
  177a's ragdoll drive (a joint a part drives is skipped) and a
  game's `late_update`, before the camera
  rigs, through the drawn poses, only while simulating; put back before
  the next frame's clips — see *A 3D limb reaches by two bones and a
  pole*. 2D's `TwoBoneIk2D` stays with the clips.
- **A predicted character's contact** (**built, stage 156**, both
  dimensions): a correction leaves the contact a snapshot carries — none —
  so `tick.predict` re-derives it (`refresh_contact`, Godot's
  `apply_floor_snap`) before the replay, and the replay snaps as the
  server's step did. Only a floor is cast for, so a crate, a wall or a
  ceiling in the character's skin does not hide it.

## 2.5D bridges

**Built (stage 157)**, as below — see *A 3D sprite is a quad through a
generated surface; 2D reaches 3D by render textures and a followed rect*.
A sprite is drawn as `builtin:plane` through a surface material generated
from its texture, frame and modes, so it is instanced, sorted, shadowed
and picked as a mesh is; a billboard's shadow is the quad the camera
sees. `UiFollow`'s target is projected through the screen camera of its
own dimension.

- **`Sprite3D`**: a texture or an atlas frame as a quad in the 3D pass,
  `pixel_size` world units per texel (Godot's default 0.01), `billboard:
  None | Full | YAxis`, alpha mask or blend, shaded or unlit, casting
  shadows when masked. `SpriteAnimation` drives its frame as it drives a
  `Sprite2D`'s. Sorted by depth with the other transparent draws; it has no
  `sort_order`.
- **A 2D scene on a 3D surface** is stage 84's render texture: a
  `Camera2D` with a `CameraTarget` draws into `x.rendertexture.ron`, and a
  surface material names that file as a texture. A 3D camera can draw into
  one too (a security monitor, a minimap shown by the HUD). A camera never
  draws a surface showing its own texture (stage 84's rule, applied to
  materials). Pointer input into a render texture's scene is **Not
  yet**; a `UiPanel3D` (below) is pressed.
- **The HUD over a 3D entity**: `Camera3D::world_to_viewport` and a
  `UiFollow` component that places a `UiRect` over an entity's projected
  position — a name tag, a health bar — working for either dimension.
- **A click in the world** (**built, stage 178**, decision 178): a
  `Pickable` — a shared mark, on a `Collider3D` or a 3D body — is told
  what the mouse and each finger do to it, in
  `Tick::pointer_events_3d` (`Enter`, `Exit`, `Press`, `Release`,
  `Click`, naming the collider met and its body). Each frame, sampled
  before the HUD's controls update and picked before the tick, every
  pointer the HUD (its controls, drawn panels and images — not text
  alone) and the touch zones leave casts `query3d::ray_from_outside`
  through the topmost 3D screen camera under it — a locked cursor from
  the screen's middle, an eye inside its own capsule passing out of it;
  every solid collider blocks, marked or not. Colliders, not the drawn
  mesh: headless, nothing read back; met where the last step left them,
  up to a step from the interpolated picture. 2D picking is **Not yet** (a `Pickable` on
  a 2D entity warns once).

157 rejected a world-space canvas: a second UI drawn in the 3D pass, a
second layout and input path. That stands for drawing UI elements as
meshes in the depth pass (Unity's world-space `Canvas`). **Built (stage
179a)**, decision 179a, is the other shape, Unreal's `WidgetComponent`
and Godot's `SubViewport` on a quad, with no second layout:

- **`UiPanel3D`**: the `UiRect`s under it are laid out by the HUD's own
  layout on the panel's points — `size × pixels_per_metre` of them,
  untouched by the screen's shrink and HUD scale — batched by the HUD's
  own batch, and drawn into a texture the engine makes (at most 2048 a
  side) only when the batch's hash or a texture it names changed, before
  the frame's shots. The texture is shown on a quad as a `Sprite3D` is,
  through a generated surface: sorted, lit or unlit, picked in the
  editor's ID pass.
- **Pressed** (**built, stage 179b**, decision 179b): every pointer the
  HUD and the zones leave meets the interactive panels' planes on its
  ray, nearest first (inside the quad, the face the renderer draws unless
  double-sided), nearer than the first solid collider (a centimetre's
  grace: a panel flush on a wall); the first whose control or drawn rect
  is there takes it, a bare part lets it on to the panel behind, and the
  hit's point in the panel's points is that panel's pointer.
  `UiControls` keeps a pointer per root — the screen, each panel — so a
  panel's buttons, sliders, scrolls, lists and text fields work as the
  HUD's; a press on a panel's control holds that pointer until release,
  off its edge or behind a wall. Where a panel's control or drawn rect
  takes the pointer it gives no world event; its bare parts and texts
  pass, as the HUD's do; while a list is open or a field typed in, every
  press is the UI's. Focus and typing are one for every root; a panel's
  button leaves no focus, its text field takes it.
  `UiPanel3D::interactive` (true) makes a sign of it.

## 3D audio

**Built (stage 158)**, decision 158. `AudioSource` and `AudioListener`
stay one component each. A source is spatialised against the listener of
its own dimension: a 2D source by 2D's pan in the plane, a 3D source by
`fanalor_audio::spatial3d` — distance attenuation by the same curve, an
equal-power pan from the source's direction in the listener's frame (its
world `Transform3D`: right is +X, forward −Z; the unit direction's x, so a
source behind is panned by its side, not flipped). A source's dimension is
its nearest transform at or above it (`hierarchy::placed_in`); with no
listener of its dimension it plays unpositioned, as with none at
all — a 2D source ignores a 3D listener and the reverse. A source or a
listener with no transform at or above it is 2D, at the origin, as
before. Both ends are
heard at their ticked pose, as 2D's since stage 150. The 3D view marks a
listener with an ear icon and draws a selected one's facing; a source's
range sphere was stage 147's. Head-related filtering and Doppler are
**Not yet** (Godot and Unity both ship plain panning as the default).
The `--3d` template puts the listener on its `Camera3D` (stage 159); the
engine does not fall back to the active camera when a scene has no 3D
listener, as Godot does — ears are an entity the editor shows and the
scene saves (decision 159).

**Built (stage 160)**: a one-shot at an entity's place,
`TickAudio::play_at(world, entity, clip, range, params)`, in either
dimension — heard as an `AudioSource` of that volume and range on the
entity would be, following it for the clip's length, each call a voice
of its own (Unity's `PlayClipAtPoint` lifetime, Godot's placement); an
entity despawned mid-sound leaves it at its last place. The courtyard's
footsteps use it.

**Built (0.6.2, #258)**, decision d163. A positional scene source beyond
its range, in either dimension (the 3D listener's distance in metres, the
2D one's in the plane), gives its mixer voice back and keeps time without
one; inside its range again it takes one at where it would be in its
clip. A full mixer takes a placed sound before one heard everywhere, the
quietest first, the music last.

## The sample: `games/courtyard`

**Built (stage 160)**, decision 160. 0.5's sample is a game crate as
`arena` is: a walled courtyard walked in the third person — a
`CharacterBody3D` moved by one `walk` function stage 161's server and
client prediction run, pushing dynamic crates and a door on a hinge
`Joint3D` — with sensor gems, a skinned character on an idle/walk/run
blend tree, a `Sprite3D` NPC with a `UiFollow` tag, a top-down
`Camera3D` minimap and a TV's 2D game through render textures, an
`AudioListener` on the camera, footsteps and a fountain, sun shadows and
an HDR sky, native and web. Its assets — level, props, sky, sprite,
character, sounds and the scene itself — are generated by committed code
and checked byte for byte, CC0. Its tests play it headless, compare its
first frame with a lavapipe reference and open its web build on both
backends; `courtyard_frame` benchmarks its whole frame on the wall clock
and on the GPU timer.

**Built (stage 161)**, decision 161: the courtyard networked as arena
is — the lobby screen, LAN discovery, join by address, a listen server,
the `courtyard-server` binary on `fanalor-server`, web clients over
WebSocket — and alone by default. The server owns the physics (crates,
door) and the gems; players are spawned per peer from a prefab the
generator cuts out of the scene; a client predicts only its own
`CharacterBody3D`, through the same `walk`, holding replicated dynamic
bodies kinematic and interpolating the rest. The prediction tells a
replay from a step's first pass (`Pass`, `Tick::predict_with_pass`), and
a replay pushes nothing. A tag is a ray tested by the server over the 3D
colliders at the shooter's view time (`rewound_3d`), held in the input
and fired by the simulation; it stuns. Interest is 14 m in space, and a
switchback tower's top floor, 16.2 m up, is out of it from the yard by
height. `cargo xtask dist` (and `--web`) package the server a manifest
names into `dist/<name>-server`.

**Built (stage 171, 0.5.1)**, decision 171: the courtyard on a phone —
its map walks by the bottom-left stick, whose push is the speed up to a
run, looks by a finger dragged on the right half (`TouchDrag` on the
rig's look actions) and tags by a button inside it, which owns its
finger; the HUD's controls line names the touch screen from the first
finger and the keys again from the next key. A client's finger becomes
the same `Steer` a key does.

**Built (stage 174, 0.6)**, decision 174: the level collides by its own
node names — the paving and the garden `-col` triangles, each wall,
tower floor and wall, flight (turned by its node) and the TV's body a
`UBX_` box, the basin a `UCX_Fountain_01` hull, each named for its render
mesh — and the scene places no level
collider of its own; a dedicated server loads the level's meshes for
them (stage 166).

**Built (stage 176, 0.6)**, decision 176: a player's feet stand on the
ground under them — the character's `FootL`/`FootR` tips each end a
`TwoBoneIk3D`, the game's `late_update` (`feet.rs`) lowering the hips by
the lower foot's drop, at most 0.35 m, and aiming each leg at its ground —
and its head turns to the nearest other player within 4 m, 60° at most
(`gaze.rs`, a `LookAt3D`).

**Built (stage 177b, 0.6)**, decision 177b: a tagged player falls as a
ragdoll for its stun on every client — its model's ragdoll made by Create
ragdoll at generation, switched in the late turn by the stun the client
sees, knocked backwards about its feet — and stands in its clip again the
frame after; the server never switches one on. The level is on every
layer; players, crates and the door on `MOVERS`; ragdolls on `RAGDOLLS`,
looking at the level and ragdolls only, and a tag's ray past them.

**Built (stage 178, 0.6)**, decision 178: the TV's `UBX_TV_01` box is
`Pickable`, and a click or a tap on it switches the TV's game on and
off on that screen.

**Built (stage 179b, 0.6)**, decision 179b: a UI panel on the north
wall beside the doorway, its Open and Close buttons pressed through the
pointer's ray; a click is sent to the server (a `DoorCommand` on the
reliable ordered channel), which moves the hinge spring's rest to 90° or
0° and puts a motor on the hinge until the door is there, then takes it
off: the spring holds the door, and a door shoved swings back.

**Built (stage 186, 0.6)**, decision 186: the camera turns by the mouse
only while a click holds the cursor (`look::turn_by_mouse`), as the 3D
template does, so a free mouse aims at the TV and the door's panel; the
pad and a finger on the right half look as before.

**Built (stage 195, 0.7)**, decision 195: the yard has one of each thing
0.7 draws — a ground of three layers in squares of 6 m, a torch whose light
casts shadows and flickers by a clip, its flame and smoke, footprints and
dust from the clips' footfall events, a ring where a tag would land, ambient
occlusion — and the options screen, for the quality, opened by a button of
the HUD, Escape or Start. Each screen makes its own effects; a dedicated
server makes none.

## WebGL2 is the floor

Every 3D stage runs on WebGPU and on WebGL2 in the web test harness, so the
design keeps to `downlevel_webgl2_defaults`: no storage buffers, no
compute, 16 KiB uniform blocks, 16 vertex attributes, a 255-byte vertex
stride, 15 inter-stage variables, no `DEPTH_CLIP_CONTROL`, 2048² textures
guaranteed, and no reversed-Z precision gain. Where WebGPU or native could
do better (clustered lights, compute prefiltering, histogram exposure), the
WebGL2-capable path is built first and the better one is a Not-yet.
`docs/WEB.md` lists what differs and records the wasm build's size, as
measured with `gltf` and `parry3d` in it and again at stage 162 (about
11 % larger than at 148: decision 162).

## Not in 0.5

Global illumination (baked or real-time), lightmaps, reflection probes;
~~SSAO~~ (built in 193), SSR, TAA, depth of field, motion blur; ~~spot and point shadows~~ (built in 190);
clustered lighting; histogram auto-exposure; terrain rendering and editing;
LOD and occlusion culling; 3D particles and decals (built in 0.7, stages 192b and 191); morph targets; chain
and full-body IK (a limb of two bones and a look-at are built, stage
176); a ragdoll blended with its animation, getting up, or replicated
(decisions 177a, 177b); 3D navigation meshes (`fanalor-nav` stays a 2D
grid); vehicles; a 3D text label; order-independent transparency;
pointer input into a render texture's 2D scene on a 3D surface (a UI
panel in the world is drawn and pressed, stages 179a and 179b); HRTF and
Doppler; 2D compound colliders; a shader graph; smoothing a predicted character's
correction, or predicting the server's bodies it touches (a predicted
player pushing a crate is corrected by up to a tick of its own speed,
decision 161). Each is a later stage with its own
spec, not scaffolding in this one.

Planned for 0.5 and not built, each a **Not yet** of its stage:

- ~~MSAA and shadow quality on the options screen~~ (built in 194 as one
  choice of three).
- The cursor's position passed to a game playing in the editor's game
  view, so a game that aims at the cursor works there; mouse look does
  (decisions 151 and 162): built in 0.5.1 (decision 167).
- Touch controls for looking and walking forward, and a jump, in the
  `--3d` template (decision 159): built in 0.5.1 (decision 170b).

## Rejected

- **3D as a parameter of 2D** (a `z` on `Transform`, a depth buffer on the
  sprite pass, `Vec3` vertices): every 2D entity would pay for a dimension
  it does not use, and painter's order and depth testing are different
  mechanisms, not settings of one.
- **One 3D `Transform` for both**, Unity's and Bevy's: decided against in
  "When 3D arrives", for the per-entity cost our storage avoids. The price
  is that a shared system is generic over two types; 133–134 pay it once.
- **A project mode** (a 2D project, a 3D project): a 3D game with a 2D HUD
  and a 2D game with a 3D background are both normal.
- **Two `World`s**, Godot's two trees: we have an ECS, which already
  separates by component.
- **"All 3D shots before all 2D shots"** as a hard order: it forbids a 3D
  picture over a 2D one. A tie-break at equal priority gives the same
  default and keeps that possible.
- **Physical light units as a different stored value** (Godot's
  `light_intensity_lumens` beside `light_energy`): switching would change
  every scene's look or need a rewrite. One stored value, two views.
