# 9. Effects and animation

Particles, drawn lines and shapes, state machines that crossfade clips
and blend them in trees, and characters made of bones. Every one
of them is a component, edited in the inspector, saved in the scene file and
drawn in painter's order with the sprites (`sort_order`, sorting layers,
lights). Clips, state machines, blend trees and layers animate 3D entities
too (*3D properties*, below); a glTF model's animations and skinned
characters are in [chapter 14](14-models.md).

## Particles

These are the 2D world's. `ParticleEmitter3D`, its twin in the 3D world —
fire, smoke, dust and sparks between the meshes — is in
[chapter 13](13-3d.md#particles).

Scene ▸ Spawn particles makes a `ParticleEmitter2D`. Its inspector is laid
out in the order an effect is built:

- **A preset** — smoke, sparks, rain — to start from. It replaces the
  motion and the look, and keeps the texture and where it draws.
- **Rate and motion**: particles a second, lifetime, speed, direction and
  spread, acceleration (gravity, wind).
- **The emission shape**: a `Point`, a `Circle` or a `Ring`, a `Box`, an
  `Edge` (a line along the emitter's x), or the `Outline` of the entity's
  own `Collider2D` — sparks off the rim of whatever it is.
- **The look over a life**: a texture; a size, and a size curve and a speed
  curve multiplying it over the particle's life; start and end colours, or
  a gradient; an alpha curve; a rotation and a spin.
- **A flipbook**: frames of an atlas played over each particle's life
  (`OverLife { cycles }`) or at a rate (`PerSecond { fps }`) — flames,
  puffs, sparkles from one sheet. Leave the frame list empty for all of
  them, or type the ones to play: `0 1 2 5`.
- Simulation (on the CPU, or the GPU for big emitters), collisions and
  sorting.

Curves are graphs: drag a key, double-click to add one, right-click to
remove it; the selected key's time, value and ease are underneath. A
gradient bar works the same way with colour stops. Each drag is one undo
entry.

While editing, the selected emitter plays in the viewport — and only that
one, so a level full of fountains stays still while you tune one. The
preview is not an edit: nothing is saved by it. **Restart** and **Burst**
fire it again.

## Lines, polygons and trails

Scene ▸ Spawn line, Spawn polygon and Spawn trail make one of each:

- **`Line2D`** — a stroke through points (in the entity's space), open or
  `closed`: a `width` and a `width_curve` along it, a colour, joints
  (`Miter`, `Bevel`, `Round`), caps at the ends (`Butt`, `Square`,
  `Round`), and a texture stretched along it or tiled. A laser, a rope, a
  route on a map.
- **`Polygon2D`** — a filled outline, concave or not, with a colour and a
  texture stretched over it. Ground, water, a shadow.
- **`Trail2D`** — follows its entity while the game runs, a point dropped
  every `min_distance`, each gone after `lifetime`: a width curve and a
  gradient by age, fading to nothing when they are not set. A sword's
  swing, a comet's tail.

**Edit points** in a line's or a polygon's inspector puts handles on the
points in the viewport: drag one, press the middle of a side to add one
there, right-click one to remove it. `Esc` ends it.

## State machines and crossfades

An **`Animator`** chooses which clip an entity's `AnimationPlayer` plays.
It runs a state machine, a `*.animator.ron` file: parameters the game sets
(`set_float`, `set_bool`, `trigger`), states that each play a clip, and
transitions between them. Give a transition a `duration` and the animator
crossfades instead of cutting: for that many seconds the clip leaving keeps
playing, the new one starts, and each property is written with their mix.

```ron
transitions: [
    (from: Some("idle"), to: "run", conditions: [Greater("speed", 0.1)], duration: 0.15),
    (from: Some("run"), to: "idle", conditions: [Less("speed", 0.1)], duration: 0.2),
    (from: Some("idle"), to: "fidget", exit_time: Some(3.0)),
],
```

Positions, scales, colours and intensities mix in proportion, rotations
the short way round, and a sprite frame switches half way. A property only
one of the two clips animates keeps that clip's value. A transition that
fires mid-fade fades on from what is showing, so nothing jumps. No
`duration` is `0`: a cut, as before.

`exit_time` is how much of the state's clip must play first: below `1.0` a
point in each loop (`0.5`, half way through any loop), from `1.0` up a
number of loops of a clip that loops — the `fidget` above waits for three
idles. On a clip that does not loop, `1.0` and above wait for its end; a
clip of no length (one key) never makes a transition wait.

The inspector lists a machine's transitions under the animator, each with
its fade in seconds; **Save** writes those durations into the file —
only them: a transition the editor ignored for a typo stays in the file
for you to fix (written as plain RON, without its comments) — and
**Revert** reads it back. Every entity running the machine
fades the new way at once.

## Blend trees

A state can play a **blend tree** instead of one clip: several clips at
once, each weighted by where a float parameter puts the game among them.
A `Blend1D` places clips along one parameter — between two thresholds the
two clips there mix in proportion, past either end the end clip plays:

```ron
(name: "move", tree: Blend1D(parameter: "speed", children: [
    (threshold: 0.0, clip: Path("animations/hero/idle.anim.ron")),
    (threshold: 1.5, clip: Path("animations/hero/walk.anim.ron")),
    (threshold: 3.5, clip: Path("animations/hero/run.anim.ron")),
])),
```

A `Blend2D` places them at points over two parameters, `x` and `y` — a
stick's direction, say, with an idle at `(0.0, 0.0)` and a walk each way
at `(1.0, 0.0)`, `(0.0, 1.0)` and so on. The game's point mixes the three
clips of the triangle around it; outside every triangle, the two of the
nearest edge. The weights follow the parameters every frame, with no
transition.

A tree's clips play **in step**: each is the same fraction through its own
cycle, and the tree's length is their weighted average, so a walk sliding
into a run keeps its stride. A state's `exit_time` counts the tree's loops.
Transitions into and out of a tree state crossfade as any other does.

A tree whose parameter is not a float, or not there, reads `0` and says so
in the log; an empty tree plays nothing. The inspector shows each tree
under **blend trees**: pick its parameters, drag thresholds and points,
drop a clip from the browser onto a row to change it or onto **add** to
add one, **Clear** a row to take its clip out — **Save** writes the trees
with the fades. `crates/fanalor-core/examples/character.rs` blends idle,
walk and run by speed on the ground and crossfades to a jump or a fall
(`assets/animations/hero.animator.ron`).

## Layers

A machine's states are its first layer. Under `layers` it can have more,
each a state machine of its own — its own states, transitions and start —
played over the ones before it and reading the same parameters:

```ron
layers: [
    (
        name: "upper",
        mask: ["arm"],
        states: [
            (name: "rest"),
            (name: "wave", clip: Path("animations/hero/wave.anim.ron")),
        ],
        transitions: [
            (from: Some("rest"), to: "wave", conditions: [If("wave")]),
            (from: Some("wave"), to: "rest", exit_time: Some(1.0)),
        ],
    ),
    (name: "breath", blend: Additive, weight: 0.5,
     states: [(name: "in", clip: Path("animations/hero/breath.anim.ron"))]),
],
```

- **`mask`** lists the entities the layer may animate, by their path
  under the animator's entity; each brings everything under it, so
  `"arm"` is the arm and its hand. No mask is everything. The wave above
  moves the arm, whatever its clip keys elsewhere.
- **`weight`** (`0` to `1`, default `1`) is how much of the layer shows.
  A game can change it while playing: `animator.set_layer_weight("upper",
  0.3)`. At `0` the layer writes nothing at all; in between, what it
  animates moves that fraction of the way from what is under it — also
  for a property nothing under it animates, which moves from the value it
  had before the layer touched it. If your game moves such a property
  itself (`translation += velocity * dt`), the layer goes over the game's
  motion; a value the game sets outright every frame shows as set, so to
  layer over that, move a parent instead.
- **`blend: Additive`** adds the layer's clips' *change from their first
  frame*, times the weight, to what is under it: a breath keyed from
  `(1.0, 1.0)` to `(1.05, 1.05)` grows any state's scale by up to 0.05.
  Key an additive clip from where it starts, often no change at all. A
  sprite frame cannot be added, and an additive layer's frame replaces
  the one under it. The default, `Override`, replaces what is under it.
- A state with neither a clip nor a tree plays nothing — in a layer, the
  usual way to show nothing until a transition calls for something
  (`rest` above). A layer that has played a clip to its end keeps its
  last frame; when it stops animating something, that goes back to what
  is under it.

The inspector lists a machine's layers — weight, blend, and the mask
(**add to mask** offers the named entities under the animator's) — and
every layer's transitions and trees; **Save** writes them with the rest.
The character example adds a squash on every landing with an additive
layer, whichever state it is in.

## Recording keys in the Timeline

Select an entity with an **AnimationPlayer** that names a clip — or one
of its named children — and the **Timeline** shows the clip: a row per
track, keys as diamonds, the playhead on top. **Preview** shows the clip
at the playhead in the viewport, without changing the scene.

Press **Record** (it turns the preview on) and editing an entity under
the player keys the clip instead of the scene: drag one with the move,
turn or scale tool, or change a position, a colour or a frame in the
inspector, and the new value is keyed at the playhead. A property the
clip did not animate gets a track, starting from the value it had, so a
move recorded at one second moves from where the entity stood. The scene
itself keeps its values; switch Record off to edit it again.

The Timeline has its own **Undo** and **Redo**: `Ctrl+Z` over the
Timeline — or anywhere while recording — takes back the last change to the
clip, a whole drag at once; elsewhere it is the scene's. **Copy** takes
the selected key, or every key at the playhead when none is selected;
**Paste** puts them at the playhead — one key into the selected track if
it animates the same property, so a position copied off one entity can be
pasted onto another's, and otherwise each key back into its own track.
`Ctrl+C`, `Ctrl+X` (copy, then delete what was copied), `Ctrl+V` and
`Delete` do the same with the pointer over the Timeline. While recording,
**Set rest** on a bone and **Fit to sprite** on a collider use the scene's
own values, not the pose. **Save** writes the clip.

## Events on clips

A clip can say when something happens — a foot comes down, a sword
swing lands — with **events**: a name at a time, an optional argument,
and an optional sound played where it happens.

```ron
(looping: true, length: 1.0, tracks: [ /* … */ ], events: [
    (time: 0.25, name: "footfall", arg: "left",
     sound: Some((clip: Some(Path("sounds/footstep.wav")), volume: 0.6, range: 15.0,
                  bus: "sfx")),
     target: "Hips/ThighL/ShinL"),
    (time: 0.75, name: "footfall", arg: "right", target: "Hips/ThighR/ShinR"),
])
```

An event fires once each time its clip's clock passes it, whatever the
frame rate: forward play fires what the frame crossed, a loop's wrap
fires the end's events then the start's, a clip started from the
beginning fires the ones at `0`, and a clip played backwards fires them
backwards. Seeking, a paused clip and scrubbing the Timeline fire
nothing — and a clip seeked to an event's time does not fire it on its
next move either; `restart` is what fires the ones at `0` again.

Your game reads them in the next frame's `update`, from
`tick.clip_events` — each with the player's entity, the clip, the name,
the argument and the weight the clip had:

```rust
for event in tick.clip_events {
    if event.name == "footfall" {
        log::info!("{:?} stepped with its {} foot", event.player, event.arg);
    }
}
```

A `sound` plays by itself at its `target` — an entity found by its path
under the player, as a track names one (empty: the player itself) — at
`volume`, heard out to `range` (the scene's units: metres in 3D; `0` is not
positional: full volume, centred), on the mixer's `bus` (empty: the
master). There is no need to handle the event too.

**Blending.** An event weighs what its clip weighs at the moment it
fires: during a crossfade, the fading clip's share at that instant; in a
layer, times the layer's weight. It fires only above its `min_weight`
(default `0`: whenever its clip shows at all) — `min_weight: 0.5`
silences a fading-out clip's footsteps. The weight decides whether an
event fires, not how loud its sound is. A clip crossfading in weighs `0`
at the fade's start, so its events at `0` are lost there: put a step
you need a little after the start, or cut to the clip.

In a blend tree only one clip fires its events: the heaviest of those
that *have* events, at its own share of the tree. A walk blended with a
run steps once, not twice, and a slow walk blended mostly with an idle
(which has none) still steps, at the walk's small share — which
`min_weight` can still silence.

In the **Timeline** the events lane sits under the ruler: **add** puts
an event at the playhead, a click opens its popup — name, argument,
time and minimum weight — a drag moves it, and a right click deletes
it; Undo covers all of it, one gesture at a time. A model's animations
keep their events in the model's import settings (`hero.gltf.import.ron`,
under `events`, by animation name): the Timeline writes them there as you
edit — the one thing it changes in a model's clip — and its Undo and Redo
write the file again. The inspector's import settings keep them too: a
Save there merges the events on disk, so it does not undo the Timeline's.

## 3D properties

Everything above works on a 3D entity too: give it an **AnimationPlayer**
(the inspector offers one on anything with a `Transform3D`) and its clip
keys these:

| Property | Keys | Of |
| --- | --- | --- |
| `Translation3D`, `Scale3D` | `Vec3((x, y, z))` | its `Transform3D` |
| `Rotation3D` | `Quat((x, y, z, w))` | its `Transform3D` |
| `Light3DColor` | `Color((r, g, b, a))`, alpha unused | whichever 3D light it has |
| `Light3DEnergy`, `Light3DRange` | `Float(…)`, never below 0 | the light (range: a point or spot light's) |
| `MeshColor` | `Color((r, g, b, a))` | its `MeshInstance3D`'s tint |

A torch that flickers is a stepped energy track on its light, and a hit
flash a colour track on the mesh:

```ron
(looping: true, length: 0.4, tracks: [
    (target: "Flame", property: Light3DEnergy, keys: [
        (time: 0.0, value: Float(1.0), ease: Step),
        (time: 0.1, value: Float(0.4), ease: Step),
        (time: 0.2, value: Float(1.3), ease: Step),
        (time: 0.3, value: Float(0.7), ease: Step),
    ]),
])
```

Record a 3D move by dragging the 3D gizmo with **Record** on, as in 2D:
the move, turn or scale is keyed at the playhead. A rotation key is shown
and typed as Euler degrees (the inspector's Y, then X, then Z) and stored
as a quaternion; what you type is what stays shown — 180° stays 180°
rather than turning into its equivalent. Between two keys a rotation
turns the short way round, and so do crossfades, blend trees and layers
when they mix two turns. A model's own animations are clips too —
chapter 14, "Playing a model's animations".

## Bones

A skeleton is entities: a root marked **`Skeleton2D`**, and under it in the
hierarchy entities with a **`Bone2D`** — each bone's own `Transform2D` is its
pose relative to its parent, pointing along its x, and `length` is how far
its tip is. Scene ▸ Spawn skeleton makes a root and one bone; a bone's
inspector has **Add child bone** (at its tip), **Set rest** (the current
pose becomes the rest pose) and **Reset to rest**; the skeleton's has
**Reset pose**. Bones are drawn over the art, and a click on one selects it;
pose it with the rotate tool (`E`).

**Cut-out characters** hang sprites on bones: parent a sprite to a bone and
it follows. **Animate** a skeleton as anything else — an `AnimationPlayer`
on the root, its clip keying the bones' rotations in the Timeline, each
bone named by its path from the root (`thigh_l/shin_l` for a shin under
its thigh).
**`TwoBoneIk2D`** on a lower bone (a shin, a forearm) bends it and its parent
to reach a `target`, named by path from the skeleton root, `flip` choosing
which way the joint bends; the inspector says why when a limb cannot be
solved. (Before 0.6 it was `TwoBoneIk`; an older scene still loads, and
`cargo xtask migrate` writes the new name.) A 3D character's limbs reach
and look with `TwoBoneIk3D` and `LookAt3D` — chapter 14, "Reaching and
looking".

The sample is a cut-out walker, its legs swung by a clip and its arm
reaching by IK:

```sh
cargo run -p fanalor-player -- assets/scenes/bones.ron
```

## Skinned sprites

Hinged cut-out parts show their joints. A **`SkinnedSprite`** is one
picture bent by several bones: a mesh whose vertices each follow up to four
bones by weight. Scene ▸ Spawn skinned sprite makes one; under a skeleton,
in its inspector:

1. Pick the texture, and **Use the skeleton's bones**.
2. **Generate mesh**: the picture's outline traced and cut into triangles,
   each vertex weighted to its nearest bones.
3. **Paint weights** where the automatic ones are wrong: a drag in the
   viewport adds the chosen bone's weight under a soft brush, Shift takes
   it away; the dots show that bone's weight from blue to red. **Auto
   weights** starts over.

The mesh and its weights are saved in the scene, and the GPU bends it every
frame — in a browser too.
