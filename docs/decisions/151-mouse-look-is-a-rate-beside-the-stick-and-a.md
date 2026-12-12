# Mouse look is a rate beside the stick, and a held cursor is a request the focus can take back (stage 151)

The overview's "Mouse look", made real: the mouse's raw motion in `Input`,
a binding that puts it on a look action beside the right stick, and the
cursor held and hidden as a window request — released on focus loss, in
the editor only while the person hands it to the game, and on the web the
canvas's pointer lock. It mirrors the 2D entries "Input actions are a map
file", "Gamepads are bindings" and "A game's window requests are carried
out between frames".

- **Raw motion apart from the cursor** (`input/motion.rs`):
  `DeviceEvent::MouseMotion` deltas (`ApplicationHandler::device_event`,
  `Input::process_device_event`) sum into `Input::mouse_motion()`, cleared
  with the frame; `mouse_delta()` stays the cursor's movement. One push of
  the mouse arrives as both on a desktop with a free cursor — counted once
  in each, and a binding reads only the device's — and as raw motion
  alone while the cursor is locked. Ignored while the window is unfocused,
  as pads are, and while a finger is on the screen (to the end of the
  frame it lifts in): a browser sends a touch's drag as raw motion too
  (winit's web runner, for every pointer type), and a touch stick must not
  also turn a look bound to the mouse. The units are the device's: counts natively, CSS pixels
  times the page's scale on the web (winit's `movementX/Y`).
- **`Binding::MouseMotion { axis, direction, scale }`**, `MouseAxis::{X,
  Y}`, Y positive **up** as a stick's: `look_up` binds `PadAxis(RightStickY,
  Positive)` and `MouseMotion(axis: Y, direction: Positive, scale: …)`, and
  an inverted look is the other direction. The spec wrote `{ axis, scale
  }`; the direction is added so `scale` stays a positive sensitivity and
  the binding reads as `PadAxis(axis, direction)` does. Equality and hash
  compare the scale by its bits (`input/binding/identity.rs`), so a
  binding is still a set key and a changed sensitivity is a changed
  binding.
- **Its value is a rate in a stick's unit**: the frame's motion that way
  per second, times `scale` (`Input::set_frame_seconds`, set by the loop
  before the actions). A stick held halfway turns at half speed for as
  long as it is held; a mouse moves a distance. Divided by the frame's
  seconds the distance is the stick's unit, so a game writes its turn
  once — `yaw += input.action_axis("look_left", "look_right") * speed *
  tick.delta` — and it runs at the same speed from either, at any frame
  rate, in the per-frame tick (pinned at 60 Hz against 144 Hz to 1e-4).
  **Read look per frame, not in the fixed tick**: the motion is the
  frame's, so a fixed tick turns by motion ÷ frame time × fixed step —
  the whole frame's push in each of its fixed ticks, none in a frame with
  none — lumpy where the frame and the fixed rates differ. 152's
  `CharacterBody3D` yaw and `CameraFollow3D` read it per frame. A motion
  binding skips the
  action's dead zone (a slow aim is not swallowed) and is not capped at 1
  (a flick turns as far as it went); `strength()` can pass 1 only
  through one.
- **Others shape it differently, and why ours fits**: Godot keeps mouse
  motion out of the `InputMap` — `InputEventMouseMotion.relative` is read
  in `_input` and the stick in `_process`, two code paths; Unity's Input
  System binds `<Mouse>/delta` and `<Gamepad>/rightStick` to one Look
  action but leaves the units mixed (a distance and a rate), which every
  project then corrects by hand; Bevy hands `AccumulatedMouseMotion`
  beside its input and leaves the joining to the game; Unreal's Enhanced
  Input joins them by scaling the *stick* by delta time, making the
  action a distance. Our actions are already analog rates with dead
  zones (stage 27b), so the mouse is brought to the stick's unit rather
  than the stick to the mouse's, and a camera rig (152's
  `CameraFollow3D`) reads one action.
- **Rebinding**: `BindingKind::MouseMotion` keeps a look action's mouse
  axis apart from its key in a rebinding row; `ActionMap::assign` sets a
  new direction or scale, and stage 88's `save_controls` keeps it — the
  overrides compare whole actions, so the scale round-trips to the bit
  through `controls.input.ron`. A mouse axis is one *control* whatever
  its scale: `rebind` takes it off another action, `conflicts` reports
  the clash, and `bind` and `unbind` replace or remove it
  (`Binding::same_control`); equality still compares the scale, so a new
  sensitivity is a change to save. A scale not finite and above zero is
  refused by `save` and `save_player` as by `from_ron`, nothing written,
  so no file is kept that the next start would refuse. `pressed_binding` never reports motion: a
  nudge of the mouse while a "press a key" prompt waits must not bind
  look. `drive_action` (the bridge, a headless hold) drives the first
  binding that can be held. A map file whose motion scale is not finite
  and above zero is refused (`MapError::BadMotionScale`), as an empty
  action name is.
- **The cursor is a window request** (`window/cursor.rs`):
  `tick.window.set_cursor_grab(CursorGrab::{None, Locked, Confined})` and
  `set_cursor_visible(bool)` wait for the frame's end and are carried out
  between frames by the loop, like fullscreen — Godot's
  `Input.mouse_mode`, Unity's `Cursor.lockState` and `Cursor.visible`,
  Bevy's `CursorOptions`, the same two settings. Reads:
  `cursor_grab()` (in effect now), `cursor_grab_wanted()` (asked for),
  `cursor_visible()`, `cursor_visible_wanted()`. The seam
  (`WindowSeam::set_cursor_grab`) answers what the platform took: winit
  0.30's `Locked` is not supported on **X11**, which falls back to
  `Confined`; `Confined` is not supported on **macOS** or **the web**,
  where the cursor stays free — each fallback warned once. The grab last
  asked for is not asked again every frame (a confined lock on X11 stays
  confined).
- **Focus takes it back**: on `Focused(false)` the cursor is let go of
  and shown at once — not at the frame's end, since an unfocused window
  may not be redrawn soon — and the game's wish is kept; on
  `Focused(true)` it is held again straight away natively. In the editor
  the game view's hold goes with the focus (the loop forgets it, and the
  game view sees the frame's `WindowFocused(false)` even when the focus
  is back by then): only a click hands the cursor over again.
- **The web**: winit calls the canvas's `requestPointerLock` at once and
  swallows its answer, and the browser grants it only with the page's
  gesture, so a lock (`Abilities::lock_needs_gesture`) is asked for at
  the end of a frame that saw a key other than Escape, a click or a touch
  go down (`Input::saw_gesture`). Escape is left out as the HTML spec
  leaves it out of the events that activate a page — and it is the key
  the browser lets go of the lock on, so it must not ask again. winit reports no `pointerlockchange`, so the loop reads
  `document.pointerLockElement` every frame (`cursor_grab_shown`); the
  browser letting go on Escape or blur reads as `cursor_grab() == None`
  with the wish kept (logged), and the next gesture locks again — never
  at the end of the frame the page let go, whatever that frame saw (a
  click that blurred the page took the lock with it). The page's lock as
  last read tells a release (`Locked` then `None`: logged, and that frame
  held off) from a request still on its way (`None` then `None`); either
  way `cursor_grab()` reads what the page has, and a request not yet
  granted is asked for again on the next gesture.
- **The editor**: the game's window requests are still dropped, but its
  cursor wish is held. In play mode the game view
  (`panels/viewport/play_cursor.rs`) hands the cursor over on a click when
  the game wants it held or hidden, and asks for it every frame it holds
  it (`UiFrame::capture_game_cursor`); Escape, Pause, Stop, another view
  or the editor losing the focus stop the asking, and the cursor is let
  go of at that frame's end while the game keeps running — Unity's Game
  view. A game's cursor wish goes with it: `UiFrame::set_game` (Stop, and
  the next Play) forgets it, so a new session holds nothing until its own
  game asks. A playing game cannot keep the editor's cursor: nothing holds it
  without a click, and nothing keeps it past a frame the editor did not
  ask. A hidden cursor is egui's `CursorIcon::None` (egui-winit sets the
  window's visibility from the icon, so the loop does not), and raw
  motion reaches the game's input only while the game view holds the
  cursor — flying the editor's 3D view never turns a playing camera.
  The click that asks for the hold is the game's too (stage 162,
  `app/game_pointer.rs`): egui keeps every pointer event over its panels,
  the game view among them, so a button pressed or the wheel turned over
  the game view while playing — or anywhere while it holds the cursor —
  reaches the game's input as well, and so does the release of a button
  the game holds, wherever it comes up. Over the game view is egui's own
  test (`rect_contains_pointer`): its topmost layer under the cursor, asked
  as the event comes, is the one the view is drawn on, so a click on a
  menu, a popup or a window over the view is egui's alone. Until then a
  game that holds the cursor on its own click, as the courtyard does,
  never got it in the editor.
- **The order at a frame's end**: the window requests are carried out
  before the frame's input ends, which says whether the frame had a
  gesture (`Input::saw_gesture`); natively and headless the order changes
  nothing else.
- `crates/fanalor-core/examples/mouse_look.rs` (`mouse_look.build.ron`):
  the shapes scene turned by the mouse or the right stick through one set
  of look actions, a click locking and hiding the cursor, Escape letting
  it go.

Pinned by `input/motion.rs` (10 counts in 1/100 s at 0.001 is a full
stick, ±1e-6, half over twice the time; 60 Hz and 144 Hz turn alike to
1e-4 in the per-frame tick; a flick reads 5, a slow aim 0.1 past a 0.25
dead zone; Y up; one push fed as cursor and motion counted once in each,
the binding reading only the motion; ignored unfocused and under a
finger), `input/map/tests.rs` (a mouse axis read from a file and
round-tripped to the bit; scales 0, −0.5, inf and NaN refused, the
message naming each), `input/player.rs` (a zero scale refused by
`save_player` and `save`, the last good file still read),
`input/rebinding.rs` (one axis at two scales clashes, is taken off by
`rebind`, replaced by `bind`, removed by `unbind`), `input/drive.rs`, `input/label.rs` (`Mouse Y+`),
`app/cursor/tests.rs` (a grab carried out between frames, let go of at
once on focus loss and asked for again on focus; X11's lock confined and
not asked again; a page locks only after a gesture and its release read
back; Escape no gesture and nothing asked in the frame the page let go;
the editor holds the cursor only while the game view asks, and raw
motion is the game's only then; an editor focus round trip with no frame
between holds nothing; Stop forgets the game's wish), `app/tick_controls.rs` (a look inverted
and made twice as sensitive, saved, drives look in the next session at
−0.72 for the push that read 0.36), the editor's
`panels/viewport/play_cursor.rs` (a click hands over, Escape takes back,
paused, unfocused, focus lost and back, or not asked holds nothing) and
`crates/fanalor-player/web/test/pointerlock.mjs`: the example built for
the web, no lock before a click, the canvas the page's pointer-lock
element after one and the game reading `Locked`, the page letting go
(`document.exitPointerLock()` — headless Chromium does not exit on a
synthetic Escape) and the game reading `None` while still asking, and a
second click locking again — on WebGPU and WebGL2, in CI.

**Not yet**:

- `Locked` falls back to `Confined` on X11 (winit 0.30 has no X11 lock);
  `Confined` falls back to free on macOS and the web; iOS and Android
  have neither.
- Pointer lock's `unadjustedMovement` (raw, unaccelerated motion on the
  web): winit 0.30 does not ask for it, so a page's motion is the OS's
  accelerated pointer.
- In the editor `Confined` confines to the editor's window, not the
  game view; a game asking only to hide the cursor has it hidden over the
  game view alone.
- In the editor's game view a playing game reads no cursor position
  (stage 162): `CursorMoved` stays egui's, and passed on it would be in
  the window's pixels, not the view's. A game that aims at the cursor,
  or clicks on what is under it, does not work there; mouse look, which
  reads raw motion, does. It needs the position mapped into the game
  view's frame. *Done in stage 167*: while the game plays, the game view
  is its screen and the cursor is read in the view's pixels
  (docs/decisions/167-the-editors-game-view-is-the-games-screen.md).
- The options screen has no sensitivity slider or invert-look toggle
  (the API — `assign` with a new scale or direction — is there).
- Mouse look in a sample game: `games/courtyard` (161) is the first.
- A look read in the fixed tick is lumpy (above); nothing smooths it —
  read look per frame.
