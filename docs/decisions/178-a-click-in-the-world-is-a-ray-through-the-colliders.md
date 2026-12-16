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
  the collider and body sections — has its checkbox, and a character, or
  an entity with a 2D collider beside its 3D one, is offered the checkbox
  alone. On an entity with no 3D collider and that is no 3D body it does
  nothing, said once after 30 frames without one (a collider a tick adds
  late is no mistake) and not again while it lives marked: "2D picking
  is not built" for a 2D entity, "no 3D collider or body" for a 3D one. A
  mark found pickable is settled: its hierarchy is not walked again.
- **Each frame, in two halves** (`app/pointer3d.rs`). *Sampled* between
  `Input::update_actions` and `update_ui_controls`, as the press finds
  the HUD: a click off an open list or a typed-in field is the HUD's — it
  closes the list, ends the typing — and must be read before the
  controls' update has done that. *Picked* last before `run_update`. The
  pointers are the mouse while the cursor is on the game's screen
  (`Input::cursor_on_screen`: seen since it last left, inside the screen)
  and no finger is down, and every finger neither a bound touch zone nor
  the UI has (`Input::world_fingers`, 170a's ownership).
- **The mouse and the fingers** (L2 of the review): any finger down
  silences the mouse, a zone's thumb and a tool's driven finger
  included — the rule `ui_input::pointer_of` gives the HUD, so the HUD
  and the world agree on which pointer there is, and a platform that
  reports a tap as the mouse too does not click twice.
- **A locked cursor** points from the game screen's middle while the
  applied grab is `Locked` — hidden where it was, the mouse turning the
  camera: Unity's `EventSystem` and Godot's viewport read a locked mouse
  as a crosshair's aim. The click that asks for the lock lands where the
  cursor was; its release, a frame later, comes up at the middle.
- **The HUD first, Godot's defaults**: a pointer over what the controls
  take a press at (`takes_press_at`: a control, or anywhere while a list
  is open or a field typed in) or over a drawn panel or image (a
  `Sprite2D` on a `UiRect`) is over nothing in the world
  (`UiControls::blocks_pointer_at`) — Godot's controls and panels stop
  the mouse (`MOUSE_FILTER_STOP`); text alone does not, as a `Label`
  ignores it, so a score over the world is clicked through. A press the
  HUD took keeps its release, wherever it comes up (Godot's GUI keeps
  the press). Fingers are asked the same; a finger on a panel is still a
  zone's for steering (170a), and picks nothing.
- **The ray**: the topmost 3D screen shot whose viewport holds the
  pointer (the frame's `screen_shots`, last drawn first; a
  render-texture camera never), through its camera's drawn pose
  (`drawn_matrix_3d`, interpolated) — and `query3d::ray_from_outside`
  with the pointer filter: a solid shape the ray starts inside is passed
  out of, not met at distance zero (Godot's `hit_from_inside = false`,
  Unity's raycasts), so a first-person eye inside its own capsule picks
  what it looks at with no filter set. The colliders are where the last
  step left them while the picture is interpolated between the last two:
  a moving pickable is met up to one fixed step from where it is drawn,
  as Godot's and Unity's physics picking meet it.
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
  grow), `PointerEventKind` (drags and the wheel may come) and
  `PointerId` (a pen, a virtual cursor a pad drives) are
  `#[non_exhaustive]`, each pinned by a `compile_fail` doctest; games
  read them and never build them. `Pointer3D` has private fields.
- **Every button**: left, right, middle, back, forward and
  `MouseButton::Other(n)`, in that order, then by number.
- **Taken away, not let go of**: a finger the platform cancels, the
  fingers and buttons the window's focus takes, and a finger whose id
  comes down again with no lift seen are released and exited with no
  `Click` (Bevy's `Cancel`). After that frame the mouse hovers and
  clicks as before: a window in the background shows what is under the
  cursor, and an X server with no window manager — the editor's Xvfb
  test — may never give the focus back.
- **Gone things**: a hovered pickable despawned or unmarked is exited the
  next frame, named once more from where the pointer last met it, and
  never again; a held press on it is dropped. A pointer that is gone (the
  cursor off the screen, a finger lifted or cancelled) exits.
- **Paused or editing**: no events. What each pointer is over is kept
  through a pause, and the first running frame tells what changed, as
  the HUD's hover does; a press is let go of (`UiControls::idle`'s
  rule), so its release after the pause clicks nothing. A world that is
  no longer the same — an editor's Stop, an undo: a physics reset asked
  for — forgets every pointer without an exit, its entities gone. A
  server has no cursor
  and no fingers: nothing is cast. A client sends what it clicked as its
  own input, as any game input.
- **The editor's game view**: nothing of its own. The game's screen in
  the editor is the view (167), so the cursor read on it and the shots
  laid on it are what a standalone run reads.

**The order 179b builds on.** The frame's pointers are sampled before
the HUD's controls update (`pointer3d/sample.rs`: each pointer, its ray,
whether the HUD has it, its buttons' edges, whether they were taken
away) and only met with the world last before the tick
(`pointer3d/pointers.rs`). A world-space panel's controls can be given
each pointer's ray before `UiControls` updates; its plane test goes
between the two halves: a ray that meets a panel nearer than the solid
hit is the panel's, and that pointer's sample carries no ray into the
world.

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
  events; a click off a typed-in field, off an open list, or on a list's
  option over the box: only the `Enter` once the HUD lets go, no press,
  release or click; a drawn panel: 0 events for the mouse and a finger,
  text alone: clicked through; a button shown over the hovered box: 1
  `Exit`; the HUD at scale 2: the button's click;
- the cursor to (20, 20): 1 `Exit`; the hovered box despawned: 1 `Exit`
  naming it, then none;
- a child collider of a `Pickable` body: events name both;
- two fingers on two boxes: 2 `Click`s, two pointer ids; a finger in a
  touch zone: 0;
- split screen: a click in the right half picks through the right camera;
- a `Pickable` on a 2D-only entity: 1 warning after 40 frames, 0
  events; a collider 5 frames late: 0 warnings; paused: none, the hover
  kept and the exit told on the first running frame; a physics reset:
  `Enter` afresh, no `Exit`;
- a locked cursor in the corner: the box at the middle entered and
  clicked; the focus lost with the button held, a cancelled finger, a
  finger lost to the focus, an id down again with no lift: `Release`,
  `Exit`, no `Click`; right, back and `Other(7)`: a press, a release and
  a click each, in order;
- a press on one box and its release on another: `Release` on the
  second, no `Click`; two presses with no release between: the second's
  click; a box unmarked and marked again while held: no `Click`; a held
  box despawned: never named again;
- a sensor in front: looked through, met with `with_sensors()`; a reach
  of 4 m and a mask without the glass's layer: as set from the tick; a
  picture in the picture over a full-screen camera: the one drawn on top
  casts; a render-texture camera on top by priority: never; the fixed
  hook: 0 pointer events while the per-frame one gets 4;
- a camera inside a capsule (a first-person body, marked): the box ahead.

`crates/fanalor-editor/tests/game_view.rs` (Xvfb, already in CI): the
courtyard's scene opened without its library, the camera stood before the
TV, in play on the game view the real pointer clicked by `xdotool` at the
view's middle: 1 `Click` on `TV_01`, counted in the log by the debug line
each pointer event writes (`RUST_LOG=fanalor_core::app::pointer3d=debug`).
The two checks of that file take the display's one pointer in turn.

`pick3d/1000-colliders` (`fanalor-bench`): a headless frame of a thousand
pickable boxes and the mouse moving between two of them, each frame's
exit and enter checked (a frame without them fails the bench);
`pick3d/1000-colliders-no-pointer`: the same frame with no mouse. A
headless session runs whole frames, so the pick is the difference: 167
against 37 µs in a quick dev-profile run.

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
  is unchanged — a tool clicks through the input it already drives. The
  editor's test counts the debug line instead, and says so.
- **A HUD element's own filter** (Godot's `mouse_filter` per control):
  the defaults above are the only ones.
