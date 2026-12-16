# A click in the world is a ray through the colliders (stage 178)

A game is told which 3D object the mouse or a finger is over, pressed and
clicked. Before this the engine had every piece — `Camera3D::viewport_to_ray`,
`query3d::ray`, the frame's shots, the HUD's controls and the touch zones —
and nothing joined them: the editor's ID-pass pick (146) is the editor's
alone.

## Prior art

- **Godot**: a `CollisionObject3D` with `input_ray_pickable` gets
  `input_event` and `mouse_entered`/`mouse_exited`, by a physics ray from
  the viewport's camera, after the GUI has had the event.
- **Unity**: an `EventSystem` with a `PhysicsRaycaster` on the camera
  sends `IPointerEnter/Exit/Down/Up/Click` to objects with colliders; the
  UI's raycasters go first.
- **Unreal**: click and mouse-over events on components, traced on the
  Visibility channel; a component that blocks the channel hides what is
  behind it.
- **Bevy**: `bevy_picking` — backends (CPU mesh picking with optional
  opt-in markers, UI, sprites, physics crates) feeding
  `Pointer<Over/Out/Press/Release/Click/…>` events that bubble up the
  hierarchy.

## Chosen

Colliders, as Godot, Unity and Unreal pick — not the drawn mesh (Bevy's
mesh backend) nor a GPU pass: it works headless, reads nothing back a
frame late, and is the ray a game already trusts. Every solid collider
blocks (Unity's, Unreal's); only a `Pickable` is told (Bevy's opt-in
markers); events name the collider and its body (149's events name
bodies).

- **`Pickable`** (`fanalor-scene`, `pickable.rs`): a mark with no
  geometry, so shared and unsuffixed (CLAUDE.md; the spec's item 9) — no
  rename when 2D picking lands. On a `Collider3D`, or on a body
  (`RigidBody3D`, `CharacterBody3D`) for every collider of its compound.
  Registered with a template; the inspector's 3D "Collision" group — under
  the collider and body sections — has its checkbox. On an entity with no
  3D collider and that is no 3D body it does nothing, said once while it
  lives: "2D picking is not built" for a 2D entity, "no 3D collider or
  body" for a 3D one.
- **Each frame before the tick** (`app/pointer3d.rs`, after the tweens,
  last before `run_update`): the pointers are the mouse while the cursor
  is on the game's screen (`Input::cursor_on_screen`: seen since it last
  left, inside the screen) and no finger is down — as the HUD's pointer
  is a finger then, so a platform that reports a tap as the mouse too
  does not click twice — and every finger neither a bound touch zone
  nor the UI has (`Input::world_fingers`, 170a's ownership). The mouse
  over what the HUD's controls take a press at (`takes_press_at`: a
  control, or anywhere while a list is open or a field typed in) is over
  nothing in the world — a finger there is the UI's already. For each,
  the topmost 3D screen shot whose viewport holds it (the frame's
  `screen_shots`, last drawn first; a render-texture camera never), the
  ray through its camera's drawn pose (`drawn_matrix_3d`, the pose the
  frame draws, interpolated) and `query3d::ray` with the pointer filter.
- **The filter** is `Pointer3D`'s: every solid collider on every layer,
  1000 m (`Pointer3D::DEFAULT_REACH`); `tick.pointer_3d.set_filter` and
  `set_reach` change it from the next frame, since the rays are cast
  before the tick. No new settings type: `Pointer3D` is engine-made, its
  fields private, so it grows without breaking a build (173b's policy
  reached by construction).
- **The pickable** a hit names is the collider when it carries the mark,
  else its body. Its enter and exit: the mouse on hover; a finger enters
  on touch, may exit and enter sliding, and exits on lift. `Press` and
  `Release` per button (a finger is the left button); `Click` when a
  button comes up over the pickable it went down over, after its
  `Release`, in the same frame. A release over another pickable releases
  that one and clicks nothing (Godot's: events are about what the pointer
  is over).
- **What a game reads**: `Tick::pointer_events_3d: &[PointerEvent3D {
  pointer: PointerId::Mouse | Finger(id), kind: PointerEventKind, entity,
  body, point, normal, distance }]`, the per-frame hook's alone as clip
  events are; `PointerEvent3D::names(e)` asks either side.
  `tick.pointer_3d.hovered()` lists every pointer over a pickable,
  `hovered_by(pointer)` and `is_hovered(entity)` ask. `Headless` has
  `pointer_events_3d()` and `pointer_3d()` for tests.
- **173b's policy**: `PointerEvent3D` (a frame's output a patch may
  grow) and `PointerEventKind` (drags and the wheel may come) are
  `#[non_exhaustive]`, each pinned by a `compile_fail` doctest; games
  read them and never build them. `PointerId` stays exhaustive — a mouse
  or a finger is the whole of what winit reports as a pointer here — and
  `Pointer3D` has private fields.
- **Gone things**: a hovered pickable despawned or unmarked is exited the
  next frame, named once more from where the pointer last met it, and
  never again; a held press on it is dropped. A pointer that is gone (the
  cursor off the screen, a finger lifted or cancelled) exits.
- **Paused or editing**: no events, and the pointers are forgotten
  without an exit — the next play enters afresh. A server has no cursor
  and no fingers: nothing is cast. A client sends what it clicked as its
  own input, as any game input.
- **The editor's game view**: nothing of its own. The game's screen in
  the editor is the view (167), so the cursor read on it and the shots
  laid on it are what a standalone run reads.

**The order 179b builds on.** The frame's pointers are made first
(`pointer3d/sample.rs`: each pointer, its ray or none, its buttons'
edges) and only then met with the world (`pointer3d/pointers.rs`). A
world-space panel's plane test goes between the two: a ray that meets a
panel nearer than the solid hit is the panel's, and that pointer's sample
carries no ray into the world.

## The courtyard

The TV's collider — the level model's `UBX_TV_01`, a 174 node — is marked
`Pickable` in the scene (by the generator, as a prefab part's override).
A click or a tap on it switches the TV's 2D game on and off, on that
screen only (`courtyard::tv::switched`); two in one frame switch it
back. `games/courtyard/tests/tv_click.rs` clicks it headless from before
the screen: 1 `Click`, the ball stands for 10 frames, a second click and
it plays again.

## Measured

`crates/fanalor-core/tests/pick3d.rs`, headless, 800 × 600, a perspective
camera at (0, 0, 5) facing −Z and a 1 m `Pickable` box at the origin:

- the cursor at (400, 300): 1 `Enter`; a click: exactly 1 `Press`, 1
  `Release`, 1 `Click`; the point within 1e-3 m of (0, 0, 0.5), the
  normal within 1e-4 of +Z;
- a non-pickable wall at z = 2: 0 events; moved to z = −2: the box's
  events again; a HUD button over (400, 300): the button's click, 0 world
  events;
- the cursor to (20, 20): 1 `Exit`; the hovered box despawned: 1 `Exit`
  naming it, then none;
- a child collider of a `Pickable` body: events name both;
- two fingers on two boxes: 2 `Click`s, two pointer ids; a finger in a
  touch zone: 0;
- split screen: a click in the right half picks through the right camera;
- a `Pickable` on a 2D-only entity: 1 warning, 0 events; paused: none.

`crates/fanalor-editor/tests/game_view.rs` (Xvfb, already in CI): the
courtyard's scene opened without its library, the camera stood before the
TV, in play on the game view the real pointer clicked by `xdotool` at the
view's middle: 1 `Click` on `TV_01`, counted in the log by the debug line
each pointer event writes (`RUST_LOG=fanalor_core::app::pointer3d=debug`);
the camera turned away, 0. The two checks of that file take the display's
one pointer in turn.

`pick3d/1000-colliders` (`fanalor-bench`): a headless frame of a thousand
pickable boxes and the mouse moving between two of them, an exit and an
enter a frame.

## Not yet

- **2D picking** (the spec's item 8): `Pickable` on a 2D entity warns.
  Its shape — sprites, colliders, both — is a later stage's.
- **A drawn mesh without a collider** is not picked (item 8).
- **Bubbling up the hierarchy** (Bevy's): a pickable's events stay on
  the collider and its body; a marked parent with no body above a
  collider is not told.
- **Drag events** and a press's capture of the pointer (Unity's drag,
  `IPointerUp` sent to the pressed object wherever the button comes up):
  a game reads `Press` and the held button. 179b drags a panel's sliders
  through its own controls.
- **Pickables on a render-texture camera's picture** (a pointer on a
  security monitor's screen picking in the world that screen shows): the
  ray stops at the monitor.
- **Wheel and hover-only events per pickable** (`scroll` over an object):
  read `Input::scroll_delta` with `hovered()`.
- **The bridge (MCP)** has no command for pointer events; `docs/MCP.md`
  is unchanged — a tool clicks through the input it already drives.
