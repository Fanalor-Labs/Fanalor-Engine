# Touch zones are rectangles in percent, a finger is its smallest zone's, and its drag is a rate (stage 170a)

Amends *Touches are pointers; a virtual stick is a binding* (d118), whose
five named zones could not place an on-screen button, and whose rule — a
finger drives every zone it went down in — made a jump button inside a
look half also look. Mirrors *Mouse look is a rate beside the stick*
(151) for a finger: what a phone needs to walk, look and jump (170b, 171).

- **Every zone is a rectangle in whole percent of the screen**
  (`input/binding/zone.rs`). The named zones are halves and quarters —
  `Anywhere` 0,0 100×100, `LeftHalf` 0,0 50×100, `RightHalf` 50,0 50×100,
  `BottomLeft` 0,50 50×50, `BottomRight` 50,50 50×50 — and
  **`TouchZone::Area { left, top, width, height }`** is any other:
  `Touch(Area(left: 75, top: 55, width: 20, height: 35), Hold)`. Whole
  percent (`u8`), so a zone is the same part of a phone in either
  orientation and of a window at any size, a file says no `0.333`, and
  two zones' sizes compare exactly (`TouchZone::area`, square percent).
  Left and top edges are in, right and bottom ones the next zone's, and
  an edge on the screen's edge reaches past it, so a finger a platform
  reports a pixel off the screen is still in the half it touched — 86's
  halves and quarters exactly (pinned point by point). The comparison is
  exact — `pixel × 100` against `percent × side` in `f64`, which holds
  both products of `f32`s without rounding — so a pixel on an edge is on
  its side at any size (as a share, 424 / 800 rounds to just under 53 %).
  An `Area` that is
  empty or reaches past an edge (`width`/`height` 0, `left + width` or
  `top + height` above 100) is **refused when a map is read or written**
  (`MapError::BadTouchArea`, `ActionMap::check_bindings`, which also
  checks scales); a fraction, a negative or a value past 255 is not even
  parsed. Built in code it is not valid (`is_valid`) and holds no point.
  A screen of no size has no zones.
- **A finger belongs to the smallest bound zone it went down in, for its
  life** (`input/touch/owner.rs`). Its owner is chosen once, by
  `Input::update_actions`, among the zones the map binds
  (`ActionMap::touch_zones`), from where it went down on the screen as it
  is then, and kept as that pixel, that screen and the owner's size: the
  screen resized or turned while it is down, or a map reloaded with a
  smaller zone under it, change nothing (a zone of the owner's exact size
  bound later over where it went down is a tie, and shares it). Every
  binding of the owning zone reads it —
  a stick and a button on one zone share a finger, as arena's `jump` and
  `zap` do. Zones of the same size are tied and all those it went down in
  have it: no hidden order picks between two parts of the screen a map
  made alike. A finger down in no bound zone drives none. On a screen of
  no size the finger waits, and is given an owner once there is one.
  **Ownership decides only among the zones the map binds**
  (`Touches::in_zone`, which keeps the bound set of the last update): a
  zone it does not bind — a raw `was_binding_pressed(Touch(Anywhere,
  Hold))` for "tap anywhere to start", with a map binding no touch at all
  — sees every finger that went down in it, as in 0.5.0. Before its first
  update a finger is read by containment alone.
- **A driven finger** (`drive_action`: the bridge, `HeldActions`,
  `Headless::press`) is one per zone and direction (its id counted down
  from `u64::MAX` by the pair), so two touch actions held at once — a
  button and a stick, a stick's two ways for a diagonal — each keep their
  own, and letting one go lifts only it. It is *placed*
  (`Touches::place`), not moved: down already slid to its offset, put
  there again on the screen as it is each time it is held (a screen that
  grew mid-hold reads a full push at the new radius), given to the zone
  it drives whatever smaller zone holds that zone's middle, and lifted as
  a cancel where it is — so a `TouchDrag` on the same zone reads no move
  as it goes down, is held or lifts. It used to go down at the middle and
  move to its offset every frame it was held, one more finger with the
  same id each time. `Headless::press` sets the headless screen first,
  so a touch action pressed before the first step is pressed at its
  zone's place.
- **`Binding::TouchDrag { zone, axis, direction, scale }`**
  (`input/drag.rs`), the twin of `MouseMotion`: a rate in a stick's unit,
  past no dead zone, uncapped, Y positive up, one *control* whatever its
  scale (`same_control`), its own `BindingKind::TouchDrag` (so `assign`
  of a stick keeps a look's drag, as the mouse's motion has its own
  kind), never pressed or driven (`is_motion`), a scale
  not finite and above zero refused (`BadMotionScale`, whose message now
  says "a motion (the mouse's, or a finger's drag)"). Its value is **how
  far a finger the zone owns moved this frame along the axis, as a share
  of the screen's shorter side, per second, times `scale`**; several
  fingers read the fastest. The acceptance's number follows: on 1200 ×
  600 the shorter side is 600, so a +100 px drag is 100 / 600 = 1/6 of
  it; over a 1/60 s frame that is 1/6 × 60 = 10 a second; times scale
  1.0, **10.0**. With `scale: 1.0` a drag of the screen's height in a
  second, on a phone held sideways, is a stick pushed fully — the
  default 170b and 171 start from. A share, so a drag reads alike on a
  phone's pixels and a desktop's; of the *shorter* side (as the stick's
  radius, d118), so a 45° drag reads alike across and along — the width
  and the height apart would turn yaw and pitch at different rates on any
  screen that is not square. Per second, so `yaw += action_axis(..) *
  speed * tick.delta` turns alike at 60 and 144 Hz (the sum is the drag's
  length ÷ the side × scale, whatever the frames). `MouseAxis` names the
  axis, as in a map file both say `axis: X`; a twin enum of the same two
  cases would be the type widened the other way.
- **Fingers keep where the frame began** (`Touch::previous`, public, and
  `Touch::moved()`): a finger new this frame began at `start`, so a tap
  that drags in one frame counts. A finger that lifts in a frame still
  counts what it moved before lifting, then is gone.
- **Lifted, cancelled, resized, reused** (`input/touch.rs`): a
  `Cancelled` finger ends where it last was — a browser's `pointercancel`
  may carry no position, and a platform taking a finger is not a move of
  it (it is still a pointer's release, as before). A screen that changes
  size (`Input::set_screen`) moves no finger: each one's next report is
  read as where the same finger is on the new screen, so its `start` and
  its frame's beginning are carried along by the jump — a stick keeps its
  push, a drag reads no turn, and its owner (the pixel on the screen it
  went down on) stays. In the editor a window's `Resized` is not taken as
  the game's screen while a game view is (`app/game_input.rs`): the
  view's size reaches the input at the frame's start, and taking both
  would re-place every finger twice. A `Started` for an id still down
  (the platform lost the lift) ends the stale finger rather than leaving
  it held for ever.
- **The engine's map walks up and down by the stick** too:
  `move_up`/`move_down` bind `Touch(BottomLeft, Up/Down)`, as dodge's
  already did, so the platformer's ladders climb on a phone; the 3D
  template's map, the engine's plus looks, follows. The other samples'
  maps are their own (arena's is 170b's).
- **The file format** is input map version 1, unchanged: `Area` and
  `TouchDrag` are new variants, so every older file reads as it did (all
  six shipped maps are pinned to read and to drive their touch bindings
  exactly as 86's rule did). A build before this one refuses a map naming
  them with a parse error naming the variant, as with `MouseMotion` in
  151. Input maps are not scenes: `cargo xtask migrate` and
  `format/migrate.rs` are not involved.
- **Native and web alike**: winit 0.30 raises `WindowEvent::Touch` for
  pointer events of type touch on the web (`pointerdown/move/up/cancel`,
  positions `offsetX/Y` times the device pixel ratio, coalesced moves as
  several `Moved`; checked in `platform_impl/web/web_sys/pointer.rs`), in
  physical pixels as natively, so one code path reads both.

**What the engines do.** Unity's Input System reads
`<Touchscreen>/touch*/delta` in pixels per frame (resolution- and
frame-rate-dependent; projects divide by `Screen.dpi` or the height and
by `deltaTime` by hand), and puts on-screen sticks and buttons in the UI
(`OnScreenStick`, `OnScreenButton`), where a finger belongs to the UI
element its press hit for as long as it is down. Godot's
`InputEventScreenDrag` carries `relative` and `velocity` in pixels and is
kept out of the `InputMap`; `TouchScreenButton` is a node with a shape
that claims the finger pressed on it. Bevy's `Touches` hands each
finger's `delta()` in pixels and leaves zones and joining to the game.
Unreal's virtual joystick places its controls as fractions of the
screen, and the first control a finger lands in captures it. Ours takes
Unreal's placement (fractions, here whole percent so a file stays
exact), the UI engines' capture for the finger's life — "smallest" is
the stand-in for "on top", since zones have no draw order and a button
is drawn over the area it sits in — and Godot's `velocity` normalised to
the screen and put in the action map beside the stick and the mouse, as
151 did for the mouse.

Rejected:

- **Fractions (`f32`) for an area**: a file saying `0.333` reads
  differently at every size and two zones' sizes would compare by
  epsilon; whole percent is fine enough for a thumb.
- **First bound zone in map order wins**: a map's actions are sorted by
  name, so renaming an action would move a button's finger.
- **Each axis by its own side**: a diagonal drag would turn yaw and
  pitch at different rates on a 2:1 screen.
- **Owner re-chosen each frame**: a finger dragged from the button into
  the look half would start looking mid-jump — what the stage removes.

**Pinned by**:

- `input/binding/zone.rs` (core): the named zones at (599, 299),
  (600, 300), (−5, 700), (1300, −5) on 1200 × 600 are 86's; `Area(75, 55,
  20, 35)` holds (900, 330) and (1139, 539), not (1140, 400), (899, 400)
  or (1000, 540), its size 700; on every screen 1 to 2000 px wide, every
  percent edge on a whole pixel puts that pixel in the right-hand area
  and the one before in the left-hand one (53 % of 800 is pixel 424);
  five bad areas are invalid and hold nothing; no screen, no zones.
- `input/map/tests.rs`: an area reads and round-trips; widths and
  heights of 0 and an area 1 % past the right or bottom edge are
  `BadTouchArea`, also refused by `save` with nothing written; 75.5, −1
  and 300 do not parse.
- `input/touch/owner.rs`, `input/touch/input_tests.rs`: a finger on the
  button presses it and its 100 px slide reads 0.0 on the right half's
  stick, one beside it reads 1.0; a reload adding a smaller zone under a
  held finger and a turn to portrait keep its owner and its push; a
  finger on a screen of no size drives nothing until one is set; tied
  sizes share; a driven finger is its zone's; a jump held 3 frames
  through `HeldActions` is one finger, new only on the first; a raw
  `Touch(Anywhere, Hold)` sees a tap beside a map with no touch and
  beside one whose button has it, while the bound half still does not;
  a driven stick reads 1.0 after the screen doubles mid-hold; jump, a
  stick's left and its up held at once all read, and jump let go leaves
  the diagonal at 1.0 each way; a driven stick reads 0 on a `TouchDrag`
  of its zone over 4 frames of press, hold and lift.
- `input/rebinding.rs`: assigning a stick to a look with a drag keeps
  both; `app/headless/tests.rs`: a touch action pressed before the first
  step reads 1.0 on the first frame; `app/game_input/tests.rs`: a window
  `Resized` while a game view is the screen leaves it 800 × 550, and is
  the screen standalone.
- `input/touch/tests.rs`: a frame's move summed from where it began; a
  cancel lifts where the finger was; a reused id ends the stale finger;
  a resize places, then moves.
- `input/drag/tests.rs`, on 1200 × 600 at 1/60 s: **a +100 px drag in
  the right half reads 10.0 ± 1e-4** on `look_right` (also in the frame
  it went down), 0 on the other looks; **a finger on the jump area
  presses jump and reads 0.0 on all four looks** as it slides 100 px;
  **300 px over 1/4 s turns 0.5 at 60 Hz and the same within 1e-4 at
  144 Hz**; 10 px up reads `look_up` 1.0; the stick's finger does not
  look; two fingers read the faster (3.0), a lifted one its last move;
  a resize mid-drag reads 0, its next 60 px 6.0; no screen, no frame
  time or a NaN scale reads 0; **scales 0, −1, inf and NaN and an area
  past the edge are refused when the map loads**.
- `tests/shipped_input_maps.rs` (core): **every shipped map** — the
  engine's, the 3D template's, arena's, breakout's, courtyard's and
  dodge's — loads, and for a finger down at 91 points over 1200 × 600
  each slid 5 ways, every touch binding's value and press equal 86's
  rule; the engine's stick slid a radius up reads `move_up` 1.0, down
  −1.0. `crates/xtask/src/new_game/tests/three_d.rs` keeps the 3D
  template's map the engine's plus looks.

## The UI pointer is a finger no zone has (*2026-12-14*, 0.5.3)

Closes this stage's "Not yet": the UI pointer followed the finger with
the lowest id wherever it went down, so a thumb on a stick slid onto
the pause button pressed it, and a stick's finger hovered every button
it crossed.

- **A finger is the UI's or a zone's, for its life, decided where it
  went down** (`input/touch/pointer.rs`). Before `Input::update_actions`
  gives the frame's new fingers their owners, the App asks the controls
  about each (`app/ui_touch.rs`, `UiControls::takes_press_at`, on the
  frame's HUD screen as the controls lay it out): **one down on a usable
  control** — a button (toggle, tab, dropdown), a slider, a text field,
  a label or handle inside one — **or anywhere while a dropdown's list is
  open or a text field is typed in** is the UI's, and is given no bound
  zone, whatever is under it: a tap off the list closes it, a tap off
  the field ends the typing (a lobby's name field over the stick's half
  on a phone), and a player typing is not steering. The open list and
  the typed-in field count only while alive and usable (laid out, not
  hidden), as the controls' update keeps them, so a dropdown hidden with
  its list open takes no stick's finger. Each finger is asked once where
  it sits in the list, not by id: Android reuses id 0, and a tap lifted
  and a thumb put down in one frame are two fingers. One down in a bound
  zone and on no control is that zone's, and never hovers, presses or
  lets go of a control, wherever it slides. One down in neither is the
  UI's, as every finger was before.
- **Since 0.6.6 an on-screen button hears a tap off a field typed in**
  (issue #292), which the bullet above kept from every zone. That was
  right for a stick and wrong for a button that is an action: a chat's
  close button took two taps, and none sufficed where the game gives the
  field the focus back each frame. Such a finger is the UI's pointer in
  the frame it goes down, so the typing ends, and has its smallest zone
  too if that is an `Area` the map binds only to `Hold`; from the next
  frame it is that zone's, and another finger has the UI. A mouse button
  bound to an action is heard the same way, typing or not. A zone also
  slid in (a stick, a drag) stays deaf, and so does a half or a quarter
  of the screen: the default map jumps by the bottom right one, which no
  player sees, and a tap to put the keyboard away would jump. Under a
  control, or while a list is open, every zone is deaf as before.
  Weighed: a mark on the zone or the action, which every game with a
  chat would have to find out about, and a new field of `Binding` that a
  patch cannot add. Pinned by `input/touch/pointer.rs` and
  `touch_tests/edges.rs`.
- **The pointer is the first finger down that no bound zone has**, still
  on the screen this frame (a lift in it included, so it is seen):
  earliest down, not lowest id — an id a platform reuses lower must not
  take the pointer from a finger mid-press. In the frame it goes down
  the pointer is read where it went down, where the UI was asked about
  it, so a finger on a button's edge that slides off within that frame
  presses the button rather than being neither the button's nor the
  zone's. With fingers down and all of them a zone's the pointer is on
  no point and has no edges. **The mouse is not read while any finger is
  down**, as before: winit 0.30's Windows backend sends a left button's
  press for every `WM_LBUTTONDOWN`, promoted from a touch or not (171's
  note on the courtyard's controls line), so reading the mouse while a
  zone's finger is down would let a thumb on the stick click through the
  emulated mouse. The UI's pointer is still one finger: a second finger
  that goes down on a button while a first (no zone's) is down is
  dropped — when the first lifts it becomes the pointer already down, so
  it hovers but presses nothing (behaviour from before, kept).
- **Kept with the owner**: the screen resized or turned, or the map
  swapped for one with no zones, leave a zone's finger a zone's until it
  lifts (as 170a keeps its owner); a cancelled finger is a lift, a
  zone's presses nothing, the pointer's is a release as before. A finger
  a tool drives (`Touches::place`) is its zone's, so a held touch action
  no longer hovers the UI. While the controls do not run (the editor
  authoring its HUD, a screen of no area) they take no finger. Native
  and web share the path (`App::advance`); the editor's game view reads
  touch as it did (167's "Not yet").
- **What a raw read sees is unchanged**: a zone the map does not bind —
  `was_binding_pressed(Touch(Anywhere, Hold))` for "tap to start" — sees
  every finger that went down in it, the UI's included.

**What the engines do.** Unity's on-screen controls are UI elements, and
the `EventSystem` raycasts the UI top first; a game keeps a finger on a
button out of its world with `IsPointerOverGameObject(fingerId)`.
Unreal's virtual joystick is a Slate widget in the viewport's overlay:
a UMG widget above it takes the hit test first, and the joystick
captures only a touch that lands on one of its controls. Bevy's picking
orders UI hits above the world's, and a UI node blocks what is under it
(`should_block_lower`). Godot's `emulate_mouse_from_touch` makes only
the first touch a mouse for `Control`s — our old rule — and a
`TouchScreenButton` reads raw touches beside it, so the two are kept
apart by hand. Ours is the first three: the UI is on top and is hit
first, at the press; then 170a's capture for the finger's life. Only a
*control* takes a finger, as Godot's labels ignore the mouse and Bevy's
`Pickable` is per node: a HUD's whole-screen root or a score label must
not swallow the stick under it.

Rejected:

- **Any UI element takes the finger**: a full-screen container or a
  panel behind the HUD would take every stick.
- **Zones first** (a control under a zone pressed only by a finger down
  in no zone): a map binding `Touch(Anywhere, …)` could press no menu.
- **The pointer re-chosen as a finger slides** (a stick's finger that
  reaches a button presses it): 170a's reason, a finger changing hands
  mid-gesture.
- **One pointer per finger** (Unity's): the controls keep one hover and
  one press; two fingers on two buttons at once is not this fix.

**Pinned by**: `input/touch/pointer.rs` (a stick's finger is no pointer
and the next one is; the first down stays the pointer over ids 7 then
3; a finger the UI took reads 0 on the stick slid 100 px left, is the
pointer, and a raw `Touch(Anywhere, Hold)` still sees it; id 0 tapped,
lifted and put down on the stick in one frame is asked about twice and
marks only the tap, the thumb reading 1.0);
`ui/controls/tests/hit.rs` (scene: a button and its label take a press,
a point beside does not; a whole-screen panel and a disabled button do
not; an open list takes a press anywhere, closed it does not; hidden
with its list open, or despawned, it takes none, shown again it does; a
field typed in takes a press anywhere, hidden it does not);
`app/ui_input/touch_tests.rs`, whole frames at 1280 × 720 with a stick
on the left half: **a stick's finger slid onto a button and lifted —
ended or cancelled — clicks 0 and hovers 0 frames**; **a second finger
taps a button while the stick steers: 1 click, and the stick's finger
then slid onto the other button and lifted adds none** (hovered 2
frames, the tap's); a finger down in no zone clicks 1, and with a map
of no touch both buttons 1 each; **a finger down on a button inside the
stick's half, slid 80 px (past the 60 px radius), steers 0, does not
press a bound `Touch(Anywhere, Hold)`, and clicks 1**, while one down
beside it steers 1.0; a stick's finger through a turn to portrait and a
map with no zones clicks 0, the next finger 1; the pointer lifting with
the stick held leaves the stick pressing nothing. `touch_tests/edges.rs`:
**a tap on the stick's half off a field being typed in ends the typing
and, slid 80 px, steers 0**, the next finger there 1.0; **id 0 tapped on
a button, lifted and put on the stick in one frame clicks 1 and the
thumb steers 1.0**, then clicks nothing; **a finger down on a button's
edge (210 of 16..216 px) and at 240 by the frame's end holds the
button**, and lifted back on it clicks 1 and steers 0.

## Not yet

- **No map ships a drag or an area**: 170b gives the 3D template its
  look drag and jump button and arena its stick's up and down; 171
  courtyard's.
- **Touch on the editor's game view** is still read in the window's
  pixels (167's "Not yet"); its zones divide the view's screen.
- **No on-screen drawing of zones**: a game draws its own hints, as the
  platformer does (the spec's non-goal, an engine on-screen control).
- **`MouseAxis` keeps its name** for the drag's axis; a neutral name with
  a deprecated alias would churn every look map's code for no change in
  any file.
