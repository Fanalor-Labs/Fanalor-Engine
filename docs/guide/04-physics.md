# 4. Physics

Three components make a body:

- **`Collider2D`** — its shape: `Box`, `Circle`, `Capsule` or a convex
  `Polygon` (Inspector ▸ Collider2D ▸ Fit to sprite traces one).
- **`RigidBody2D`** — how it moves: `Static` (walls), `Kinematic` (moved by
  its velocity, pushes but is not pushed), `Dynamic` (gravity, mass,
  impulses). `bullet: true` keeps a fast body from tunnelling.
- **`PhysicsMaterial`** — `friction` and `restitution` (bounce).

A collider with no body is static. `Sensor` makes a collider detect
without pushing: pickups, triggers. The 3D world has its own pair,
`Collider3D` and `RigidBody3D`, with the same ideas (*3D bodies*, below);
`PhysicsMaterial`, `CollisionLayers` and `Sensor` are shared.

## Contacts

`tick.events` in `fixed_update` lists every pair that began or stopped
touching this step. A solid pair touches while it overlaps or is a hair
apart (`SolverParams::touching_distance`, 2 cm by default), so a ball that
bounces off a wall without ever sinking into it still began touching it;
a sensor touches only what overlaps it. `tick.contacts` is different: the
solid overlaps at the step's start, resting and sleeping ones included (no
sensors, and not the pairs that are only a hair apart):

```rust
for event in tick.events {
    if event.touch == Touch::Began {
        if let Some(other) = event.other(player) {
            if tick.world.get::<Coin>(other).is_some() {
                tick.world.despawn(other);
            }
        }
    }
}
```

`games/breakout` is a whole game on this: a ball with no gravity and a
bounce of one, bricks taken on `Began`.

## Characters

`CharacterBody2D` goes on a collider with no `RigidBody2D`: the physics
step does not move it (to the bodies it moves, it is a wall), the game does,
with `move_and_slide`, which slides it along what it hits, with a floor,
slopes and steps — what a platformer's walker wants instead of a dynamic
body tipping over. `OneWay` makes a platform passable from below. The game
moves it in `fixed_update`, falling by the world's gravity, `tick.gravity`:

```rust
velocity.x = tick.input.action_axis("move_left", "move_right") * 4.0;
velocity += tick.gravity * tick.delta;
if let Some(slide) = move_and_slide(tick.world, player, velocity, tick.delta) {
    velocity = slide.velocity; // less what went into walls, floors, ceilings
}
```

Three more fields (Inspector ▸ Character), all off by default:

- **`push_force`** (newtons) — a dynamic body it walks into is shoved,
  at the contact point (a tall crate pushed low tips), by up to that force
  and never faster than the character walks. A heavier crate moves less
  and slows the character to its pace; a light one is walked on at about
  full speed, and one pinned against a wall stops it as a wall does. A
  crate is pressed when landed on, not while stood on, so it can sleep. The body still stops the character for that step, so neither goes
  through the other, nor a crate through the wall behind it.
- **`constant_speed_on_slopes`** — up or down a slope it covers the same
  ground across per second as on the flat, and stays on a slope walked
  down without needing `snap`.
- **`carry_rotation`** — a turning platform turns the character's own
  rotation too, not only carries it round. Off keeps a capsule upright.

`games/platformer`'s walker is one: it pushes the level's crates — the
dark one is heavier — and climbs the hill at walking speed.

## Tiles

A `Tilemap` layer with `collision` on is solid: the engine builds static
colliders from its tiles, and rebuilds them as they are painted. Each
frame of the layer's atlas can say how its tiles collide, in the layer's
`tile_data` — edited in the inspector's "Tile N" section for the tile
picked in the palette:

- `Full` (the default): the whole cell; neighbouring full tiles merge into
  one box.
- `Empty` ("None" in the inspector): walked through — a ladder, a
  doorway, a background tile.
- `Half(Bottom)` (or `Top`, `Left`, `Right`): half the cell.
- `Slope(left: 0.0, right: 1.0)`: a floor from one height to another, in
  fractions of the cell — `(0, 1)` is 45°, `(0, 0.5)` then `(0.5, 1)` a
  gentle slope over two tiles.
- `Polygon([...])`: any outline in the cell, colliding as its convex hull.

A shape turns and mirrors with its tile, so one slope frame mirrored is
the slope down. A `CharacterBody2D` walks up and down slopes as it walks on
the flat.

A frame can also carry values a game reads — `custom: {"ladder": true,
"damage": 5}` — by cell with `Tilemap::custom_at`, or by a point in the
world:

```rust
use fanalor_scene::tilemap::query::custom_under;

let on_ladder = custom_under(tick.world, position, "ladder")
    .is_some_and(|(_layer, _cell, value)| value.truthy());
```

The platformer's level has both: a hill of slope tiles, and a ladder of
`Empty` tiles marked `ladder` that `games/platformer/src/ladder.rs` climbs.
In the scene file it reads:

```ron
tile_data: {0: (shape: Slope(left: 0.0, right: 0.5)), 1: (shape: Slope(left: 0.5, right: 1.0)),
            3: (shape: Empty, custom: {"ladder": true})},
```

## Joints

A `Joint2D` holds two bodies together, or one to the world. It lives on
any entity: `a` is the first body (none: the entity itself), `b` the
second (none: the world, and `anchor_b` is then a point in the world).
Physics ▸ Join selection hinges the selected bodies; the inspector's Joint
section picks the kind and edits every part of it. An anchor is in its
body's own space, turned and moved with it but never scaled:
`Joint2D::anchor_on(transform, point)` gives the anchor at a world point.
A motor, spring or limit taken off while the game runs stops acting on the
next step.

- **`Revolute`** — a hinge. Optional `limit`, `motor` and `spring` (a
  `RestSpring` turning it back to `rest` radians: a door that closes
  itself, a flipper).
- **`Distance`** — a rod, a rope (`min` 0), or a spring about `length`.
- **`Weld`** — the two held as one.
- **`Wheel`** — put it on the wheel, `b` the chassis: the wheel's anchor
  stays on a line along `axis` (in the chassis's space), sprung by a
  suspension `RestSpring`, and turns freely; a `motor` drives the car,
  and a motor at speed zero is a brake.
- **`Prismatic`** — a slider: `a` moves only along `axis` (in `b`'s
  space), its angle held; `limit`, a `LinearMotor` and a `spring` along
  the axis. A lift, a piston, a drawer.
- **`Mouse`** — `a`'s anchor pulled to the target, `anchor_b`, by a
  spring no stronger than `max_force`. Move the target to drag the body.

A car's front wheel, in the scene file:

```ron
"Joint2D": (b: Some("…chassis id…"), anchor_b: (0.7, -0.6),
            kind: Wheel(axis: (0.0, 1.0),
                        spring: Some((hertz: 4.0, damping_ratio: 0.7)),
                        motor: Some((speed: -10.0, max_torque: 20.0))))
```

While the scene plays in the editor, dragging a dynamic body (anywhere
the gizmo is not) pulls it with a mouse joint, through the solver: it
swings, collides and drags what it is joined to.

**Breaking.** `break_force` (newtons) and `break_torque` (newton-metres)
on any joint — off by default — break it when the load passes them: the
`Joint2D` is removed and `tick.broken_joints` reports it once, as
`tick.events` reports a touch:

```rust
for broken in tick.broken_joints {
    // The joint is already gone; the plank it held now falls.
    log::info!("a joint on {:?} broke under {} N", broken.entity, broken.force);
}
```

A bridge of planks with `break_force` set gives way under a heavy enough
crate. Stopping play in the editor puts every broken joint back.

## Queries

`fanalor_physics2d` answers ray casts, shape casts and point queries against
the world's colliders, filtered by `CollisionLayers`.

Physics ▸ Show colliders draws every shape and contact in the editor.

## Paths around walls

`fanalor_core::nav` finds a way through the level for something that
cannot just walk straight at its target. A `NavGrid` is baked from the
scene's colliders that do not move — static bodies, plain colliders, a
solid tilemap's boxes; not sensors, one-way platforms or characters —
grown by the agent's size, so a path through free cells is one it fits
along:

```rust
use fanalor_core::nav::{NavGrid, NavSettings, Path};

// In `start`: bake once. A game whose walls move bakes again.
self.grid = Some(NavGrid::bake_all(
    tick.world,
    &NavSettings::default().with_clearance(Vec2::splat(0.3)), // half the chaser's size
));

// In `fixed_update`: a new path now and then, a step along it every tick.
if let Some(grid) = &self.grid {
    self.path = grid.find_path_closest(here, target).unwrap_or_default();
}
let heading = self
    .path
    .next_point(here, 0.1)
    .map_or(Vec2::ZERO, |point| (point - here).normalize_or_zero());
move_and_slide(tick.world, chaser, heading * 3.0, tick.delta);
```

`find_path` answers `None` when the target cannot be reached;
`find_path_closest` goes as near as it can. `NavSettings` also sets the
cell size (a quarter unit by default), the collision layers that count as
walls, and whether a path steps diagonally. `cargo run -p fanalor-core
--example topdown` is a chaser that follows you through a maze this way.

## 3D bodies

3D has its own pair, beside the 2D one and never touching it:

- **`Collider3D`** — `Sphere`, `Box`, `Capsule`, `Cylinder`, a
  `ConvexHull` of points, or a triangle `Mesh`, with an `offset` from the
  entity's origin. A mesh collider is for level geometry: on a dynamic
  body it is refused, and the inspector says so under the shape, unless
  it is `convex` (below).
- **`RigidBody3D`** — `Static`, `Kinematic` or `Dynamic`, as in 2D; its
  mass is a total in kilograms or a density in kg/m³, and each axis of
  travel and of turning can be locked.
- **`PhysicsMaterial`** — the same component as 2D's.

```rust
let crate_box = world.spawn();
world.insert(crate_box, Transform3D::from_translation(Vec3::new(0.0, 2.0, 0.0)));
world.insert(crate_box, Collider3D::cuboid(Vec3::splat(0.5)));
world.insert(crate_box, RigidBody3D::new_dynamic(10.0));
```

The 3D world steps in the same fixed tick, after 2D, and only while some
entity has a `RigidBody3D` (or the last one just went and what it touched
must end). `app.gravity_3d` is −9.81 m/s² along Y. A world with no body
is solid all the same: a character's move and every query meet its
colliders, a mesh's included.

A body may have children that take no part in physics — a model, a
light, a camera arm — and they follow it. A body cannot be a child, in
either dimension, nor can a 2D collider: the hierarchy refuses the
parenting.

### Compounds

A `Collider3D` on a body's child — or grandchild, with no other body
between — is part of that body: a crate of three boxes, a chair of a
seat and four legs. The body is weighed from all of them at once (a
total mass is spread over their volume, its centre and its resistance
to turning summed as one shape) and moves them as one. A `Collider3D`
with no body above it is static, where the hierarchy puts it: a level's
walls under a `Level` entity move with it in the editor and collide
where they are drawn.

```rust
let chair = world.spawn();
world.insert(chair, SceneId::new());
world.insert(chair, Transform3D::from_translation(Vec3::new(0.0, 1.0, 0.0)));
world.insert(chair, RigidBody3D::new_dynamic(6.0));
world.insert(chair, Collider3D::cuboid(Vec3::new(0.25, 0.03, 0.25))); // the seat
let back = world.spawn();
world.insert(back, SceneId::new());
world.insert(back, Transform3D::from_translation(Vec3::new(0.0, 0.3, -0.22)));
world.insert(back, Collider3D::cuboid(Vec3::new(0.25, 0.3, 0.03)));
hierarchy::set_parent(&mut world, back, chair)?;
```

`CollisionLayers` and `PhysicsMaterial` on the body apply to every
collider of it that has none of its own. A `Mesh` collider can only be
part of a static compound, unless it is `convex: true` — the hull
wrapped round the mesh, which a moving body can use. Select a body in
the 3D view to see its colliders, and its children's, drawn as
wireframes; the inspector says under each collider which body it is part
of.

### Models with colliders

A model's import settings (chapter 14) make the colliders: `colliders:
Convex` gives each of its meshes a convex `Mesh` collider, `colliders:
Mesh` the exact triangles. A node named for collision — `Floor-colonly`,
`UBX_Wall_01`, `UCX_Crate_01` — makes its own collider whatever that
says, a mesh such nodes name (`Crate`) collides by them alone, and the
collision-only ones are never drawn (chapter 14, "Colliders by name").
With no body, a model is static level geometry; add a `RigidBody3D` to
an instance's root and it is a compound of its meshes' hulls — a crate
that lands and tumbles. A dedicated server, which has no renderer,
loads the models a mesh collider names — their triangles, not their
images — so a level's mesh floor holds there as it does in the game.

### Layers, sensors and events

`CollisionLayers` and `Sensor` are the same components as 2D's. A
sensor detects without pushing; under a body it is its own thing — a
pickup radius on the player — and never meets the body it hangs from.

`tick.events_3d` lists what began and stopped touching, as
`tick.events` does in 2D, once per begin and once per end. A side is a
body, however many colliders of it touch, a static collider, or a
sensor:

```rust
for event in tick.events_3d {
    // The coin is a sensor: the player walking into it takes it.
    if event.touch == Touch::Began && event.other(player) == Some(coin) {
        tick.world.despawn(coin);
    }
}
```

### Sleeping

A body that has been still for half a second, with everything it rests
on, stops being simulated until something disturbs it — touches it,
moves it or what it rests on, gives it a velocity, changes its colliders
or its `RigidBody3D`, or moves a collider into it: a settled pile costs
almost nothing. `can_sleep: false` on a `RigidBody3D` keeps it awake.

### Characters in 3D

`CharacterBody3D` is `CharacterBody2D` in three dimensions, with the same
fields: put it on an entity with a convex `Collider3D` — a capsule,
usually — and no `RigidBody3D`, and move it with
`fanalor_core::physics3d::move_and_slide` from `fixed_update`, falling by
`tick.gravity_3d`. It walks up a ledge as high as `step_height` (0.35 m),
stands on slopes up to `floor_max_angle` (45°) and slides off steeper
ones, keeps to a floor it walks down (`snap`), pushes crates with
`push_force`, and rides a moving or turning platform however the platform
is moved. Up is +Y.

```rust
use fanalor_core::physics3d::move_and_slide;
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{CameraFollow3D, CharacterBody3D};

// fixed_update: walk where the camera faces, level, and fall.
let (forward, right) = tick
    .world
    .get::<CameraFollow3D>(camera)
    .map_or((Vec3::NEG_Z, Vec3::X), |rig| rig.flat_basis());
let stick = Vec2::new(
    tick.input.action_axis("move_left", "move_right"),
    tick.input.action_axis("move_back", "move_forward"),
);
let walk = (forward * stick.y + right * stick.x) * 4.0;
velocity.x = walk.x;
velocity.z = walk.z;
velocity += tick.gravity_3d * tick.delta;
if let Some(slide) = move_and_slide(tick.world, tick.physics_3d, player, velocity, tick.delta) {
    velocity = slide.velocity;
}
let grounded = tick
    .world
    .get::<CharacterBody3D>(player)
    .is_some_and(|body| body.is_on_floor());
```

The character's model goes under it, as a child: it follows, and its
colliders — a model imported with `colliders: Convex` — are the
character's own, never in its way. The capsule does not turn: turn the
model instead, in `update`, once a frame, where the camera's look is read
(chapter 13, *A third-person camera*). A character is drawn between its
ticks like a body (*Smooth motion*, below), and it is a root: it cannot be
a child.

### Queries in 3D

`fanalor_core::query3d` asks the 3D world a question without
stepping it, with the same `QueryFilter` as 2D:

```rust
use fanalor_core::{query3d, QueryFilter};
use fanalor_scene::{ColliderShape3D, Transform3D};

// The first thing 50 m ahead, not the player's own colliders.
let filter = QueryFilter::new().excluding(player);
if let Some(hit) = query3d::ray(tick.world, tick.physics_3d, eye, ahead, 50.0, filter) {
    log::info!("{:?} at {} m, facing {}", hit.body, hit.distance, hit.normal);
}
// A ball thrown along `throw`: where it would first touch something.
let ball = ColliderShape3D::Sphere { radius: 0.2 };
let hit = query3d::shape_cast(tick.world, tick.physics_3d, &ball, &start, throw, filter);
// Everything inside a box.
let inside = query3d::overlap(tick.world, tick.physics_3d, &box_shape, &at, QueryFilter::new());
```

A hit names the collider (`entity`) and what it moves with (`body`);
excluding a body excludes all its colliders. Sensors are left out unless
the filter asks for them (`with_sensors`).

A 3D query, and a character's move, costs what is near it, however much
the level holds: there is no need to put far things on layers of their
own to keep them out of it. It answers for the colliders where they are
at that moment, so it looks again at each one written since the last
query, and at everything under an entity that was. Two habits keep that
small:

- Change the ones you mean to change, with `world.get_mut`. A walk of
  `world.query_mut` over `Transform3D`, `Collider3D` or `Parent` counts as
  a write of every one, changed or not, and the next query looks at them
  all.
- Do such a walk, or move the root a whole level hangs under, once a tick
  and before the characters move, not before each of them. It costs the
  next query alone: with 800 colliders under one root, some 150 µs where
  the ones after it cost under 1, and two or three times that if the root
  jumps further than they are wide.

### Fast bodies

A body that would cross more than its own thickness in one tick is caught
before it goes through: a ball at 300 m/s stops at a 5 cm wall. It is on
by default and costs little: on a thousand-body pile, about 0.03 ms a
step (around 1 %) while some body is fast, and at most 0.03 ms otherwise;
`SolverParams::continuous` turns it off. It sweeps against static
colliders; a kinematic body, or two fast bodies meeting, rely on the
ordinary contacts.

### Joints in 3D

A `Joint3D` is `Joint2D`'s twin: it lives on any entity, `a` is the first
body (none: the entity itself), `b` the second (none: the world, and
`anchor_b` is then a point in the world). Anchors are in each body's own
space, turned and moved with it, never scaled
(`Joint3D::anchor_on(transform, point)`). An axis is in `b`'s space.
`reference` is `a`'s rotation in `b`'s frame where the joint stands at
zero: hinge angles, limits, a ball's cone and twist, and the turn a fixed
joint or slider holds are measured from it. Identity, the default, means
the two as they were placed.

- **`Fixed`**: the two held as one.
- **`Hinge`**: turns about `axis` only. Optional `limit` (radians from
  the reference), `motor` and `spring` (a `RestSpring` towards `rest`
  radians). A door, a wheel, a flipper.
- **`Ball`**: turns every way about the anchor. Optional `cone_limit`
  (radians `a`'s axis may swing from `b`'s) and `twist_limit` (about the
  axis). A shoulder, a chain link, a pendulum.
- **`Prismatic`**: slides along `axis` only, its turn held. Optional
  `limit` (metres), `LinearMotor` and `spring`. A lift, a piston, a drawer.
- **`Distance`**: the anchors kept between `min` and `max` metres apart.
  `min == max` is a rod; `min` 0 is a rope that goes slack. A `spring`
  softens both limits, which makes a bungee.
- **`Mouse`**: `a`'s anchor pulled to the target, `anchor_b`, by a spring
  no stronger than `max_force`.

A door, hinged to the world at its edge, opening a quarter turn:

```ron
"Joint3D": (anchor_a: (-0.5, 0.0, 0.0), anchor_b: (2.5, 1.0, 0.0),
            kind: Hinge(axis: (0.0, 1.0, 0.0),
                        limit: Some((lower: 0.0, upper: 1.5708))))
```

A selected joint draws its anchors, the line between them, its axis and
its limits in the 3D view. These are a hinge's arc with a ray at its
current angle, a slider's travel, a ball's cone and a distance's range.
The inspector's Joint 3D section edits every part. While the scene plays,
dragging a dynamic body in the 3D view (anywhere the gizmo is not) pulls
it with a mouse joint. The target moves on the plane through the grip that
faces the view.

Breaking works as in 2D. Past `break_force` or `break_torque` the
`Joint3D` is removed and `tick.broken_joints_3d` reports it once:

```rust
for broken in tick.broken_joints_3d {
    log::info!("{:?} let go under {} N", broken.entity, broken.force);
}
```

The two bodies of a joint do not collide unless `collide_connected` is
set. A joint whose bodies are all asleep costs nothing. A driven joint
(motor, mouse) keeps its bodies awake. Changing or removing a sleeping
body's joint wakes it.

## Smooth motion

Bodies move in the fixed tick, 60 times a second, and a frame is drawn as
often as the display refreshes. At 144 Hz a body drawn at its last tick's
pose stands still for two or three frames and then jumps, and a camera
following it makes that plain. Turn on interpolation in
`default.render.ron`, at the asset root:

```ron
(version: 1, physics_interpolation: true)
```

Every `RigidBody2D`, `CharacterBody2D`, `RigidBody3D` and `CharacterBody3D` is then drawn
between its last two ticks, a tick behind and evenly spaced, in both
dimensions; so is everything parented under one, and a camera riding one
or following it with `CameraFollow2D` or `CameraFollow3D`, which aim at it
as drawn in the same frame. The transform itself keeps the
tick's pose: your code, the physics, picking and the network read where
the body really is.

Something the fixed tick moves by hand — a platform, a projectile with no
body — gets the same with Inspector ▸ "interpolated pose", the
`InterpolatedPose` component. What the per-frame tick moves needs nothing:
it is drawn where it is.

A teleport in the fixed tick would slide across the gap over a tick. Reset
the entity after moving it:

```rust
if let Some(transform) = tick.world.get_mut::<Transform2D>(player) {
    transform.translation = spawn_point;
}
fanalor_scene::reset_interpolation(tick.world, player);
```

It also keeps a 3D emitter under it from leaving particles along the jump
(chapter 13).

A newly spawned body needs no reset: it starts where it is.
