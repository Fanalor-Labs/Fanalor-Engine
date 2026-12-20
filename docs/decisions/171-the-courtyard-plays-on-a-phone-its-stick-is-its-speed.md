# The courtyard plays on a phone: its stick is its speed, and its controls line names what was last played with (stage 171)

Closes 170a's *Not yet* "no map ships a drag or an area" for the 3D
sample, as 170b did for the `--3d` template: what the user decided for
0.5.1 (the spec's *Decided with the user*, 2). The courtyard's play
needed no engine change — only its map, one game file and its tests —
because a finger is read into the same actions a key is, and everything
the game does starts from those actions. Its review found one engine
bug a touch-only player meets first: the web player started the sound
on a touch's down, which a browser does not allow (below).

- **The map** (`games/courtyard/assets/default.input.ron`), the 3D
  template's layout (170b):
  - `move_forward`/`move_back`/`move_left`/`move_right` gain the
    bottom-left stick, `Touch(BottomLeft, Up/Down/Left/Right)`.
  - `look_*` gain `TouchDrag(zone: RightHalf, …, scale: 1.0)` after the
    mouse and the right stick: the camera's `CameraFollow3D` reads its
    look actions itself, so a finger dragged on the right half turns it
    as the stick does — a drag of the screen's shorter side in a second
    is the stick pushed fully, 2.5 rad/s at the scene's `look_speed`.
    The mouse's motion and the drag sit on the same actions, as the
    mouse and the stick already did (stage 151): nothing gates the
    courtyard's look by the cursor, which a phone never holds. (The
    template keeps the mouse on its own `mouse_look_*` actions, which
    its game reads only while a click holds the cursor, and puts the
    drag on the rig's; the courtyard's rig reads the mouse too, so both
    share its actions.)
    *Amended by 186:* a free mouse turned the courtyard's camera, so the
    TV and the door's panel (stages 178, 179b) could not be aimed at.
    The courtyard now does as the template: the mouse is on its own
    `mouse_look_*` actions, read only while a click holds the cursor
    (`look::turn_by_mouse`, turning the rigs with look actions), and
    `look_*` keep the right stick and the drag.
  - `tag` gains a button low in that half,
    `Touch(Area(left: 75, top: 55, width: 20, height: 35), Hold)` —
    900..1140 × 330..540 px on 1200 × 600 — the template's jump button's
    place. The finger on it is the button's (170a: the smallest zone it
    went down in), so a tag does not also look; the rest of the half
    looks.
  - **`run` gains all four ways of the stick.** The courtyard walks at
    2 m/s, so a walk-only stick tops out under the spec's 2 m in 60
    frames (1.87 m measured, from a stand). A thumb has the travel a key
    lacks: run is held from the action's dead zone (a quarter of the
    stick's radius), exactly where walking starts — the same binding's
    value past the same default dead zone — so the speed rises without a
    step from nothing to a run at a full push (5 m/s; half a push is a
    third of the way, 1.65 m/s, the walk's speed nearly). Whichever way
    it is slid, as Shift runs whichever way the keys walk. The keys, the
    pad's stick (which still walks, and runs by its trigger) and every
    other binding are as they were; `Key` stays the first binding of
    each, so `Headless::press`, the bridge and `HeldActions` still drive
    a key.
- **Networked play is the same path.** A client's `Pilot::Keys` reads the
  actions into a `Steer` (`steer.rs`) and sends that; the server steps
  the player from the `Steer`, never from the input. A finger changes
  only what made the actions. Pinned: a client's thumb walks its player
  3.39 m on the server, the client's own world (predicted and
  corrected) agreeing to 0.0000 m once it stops.
- **The HUD's controls line names what was last played with**
  (`src/controls.rs`, `controls::Line`): the keys' line the scene starts
  with (`Line::Keys`, whose words and place the scene generator now
  takes from it, as it does the gem count's `hud::line`), the touch
  screen's
  (`controls::TOUCH`: "Left thumb: walk, push far to run   Drag right:
  look   Tap low right: tag") from a frame in which a finger went down,
  and the keys' again from a frame in which a key, a pad button or a
  stick past half way went down (`Input::pressed_binding`'s key, and
  the pads' own reads) — since 2026-12-14 a pad's own line from the
  pad's (below). A frame that asks for nothing touches nothing,
  so the line is kept — and the first frame, untouched, is the reference
  picture's. A frame with a finger and a key is the finger's.
  - **The touch line moves off the thumbs.** The keys' line runs along
    the bottom-left, exactly under the left thumb on a phone, and at
    720 points past a portrait phone's width. The touch line goes under
    the gem count — from 16 points in to 16 short of the minimap, from
    58 down to the minimap's foot at 216 — and wraps at that box's width
    (`Text::max_width`), so on a narrow screen it is a column of lines
    beside the minimap rather than a line off the edge. The keys' line
    goes back where the scene put it, unwrapped.
  - **It flips back**, rather than staying the touch line once seen (the
    platformer reveals its touch outlines for good): a laptop's touch
    screen brushed once would otherwise keep naming fingers to someone
    playing on the keys, and a phone with no keyboard never flips back.
  - **Not on a mouse click or the mouse's motion.** A mouse alone cannot
    walk the courtyard, so a click says nothing about which way the
    player plays, and a platform may click for a tap: winit 0.30's
    Windows backend sends a left button's press for every
    `WM_LBUTTONDOWN`, without asking whether Windows promoted it from a
    touch (`platform_impl/windows/event_loop.rs`). The web backend does
    not (pointer events of type touch become `Touch`, nothing else:
    `platform_impl/web/web_sys/pointer.rs`), nor do Android and iOS.
  - **A pad has its own line** (*2026-12-14*, 0.5.3; it brought back
    the keys' line until then): `controls::PAD`, "Left stick walk   Left
    trigger run   Right stick look   Right trigger tag", named from the
    map's pad bindings (the West face button also tags; the line leaves
    it out as the keys' line leaves out the arrows), from a frame in
    which a pad button or a stick past half way went down; a key brings
    back the keys' line, a finger the touch line. A key and a pad in one
    frame are the keys' (`Input::pressed_binding` reads a key first); a
    finger still wins over both. It sits **in the keys' place,
    unwrapped**, not in the touch line's box: a pad player's thumbs are on the pad, so
    nothing covers the bottom-left, and a player moving between the
    keyboard and a pad reads the new words where the old ones were —
    CommonUI swaps a prompt's glyphs in the same widget. It is no wider
    than the keys' line (498.9 points to 520.5, measured with the face),
    so it fits wherever that one does. It does not wrap: a UI text hangs
    from its box's top, so a second line in the bottom-left box would run
    below the screen's foot, and growing the box upward would lift the
    single line off its place on every wide screen. A portrait phone with
    a pad runs it past the edge, as it does the keys' line.

- **The lobby screen is laid out for a phone** (*2026-12-14*, 0.5.3).
  The courtyard's copy of the engine's prefab
  (`assets/prefabs/lobby.prefab.ron`) was a 520 × 620-point column of
  34-point controls: on a phone held sideways (844 × 390 CSS pixels,
  laid out on 1168.6 × 540 points, 0.722 CSS pixels a point, d155) its
  top and foot ran off the screen and each control was 24.6 CSS pixels
  tall; even a 1200 × 600 window cut 10 points off either end. Now:
  - **A 524-point square**, centred. `UiScaling`'s default lays a
    screen's shorter side out on 540 points whenever that side is under
    540 (and over the floor), and on more when it is not, so the square
    fits a phone held either way and any window from 540 up, with no
    code: the engine's rule does the fitting, the prefab only keeps
    inside it. Portrait (390 × 844) is the same 540 points across.
  - **Every control a finger presses is 72 points tall**: 52.0 CSS
    pixels on a 390-pixel-tall phone and 48.0 on a 360 (an Android phone
    held sideways) — Material's 48 dp and Apple's 44 pt both there, a
    CSS pixel being a dp and a point. Under Safari's bars, about 340 CSS
    pixels tall in landscape, it is 45: past Apple's 44 pt, short of
    Material's 48 dp (an Android browser's bars leave more).
  - **One column the arrows can walk.** The menu runs Name, Address,
    Join by address, the server list (one 72-point row in view, the rest
    scrolled, which the focus does as it moves), and Host and Find on
    LAN side by side at its foot; the room the players, Ready and Start
    side by side, Leave. The navigation scores a control by how far
    ahead it is plus twice how far aside (`focus::next`, Godot's rule),
    so a pair side by side between two whole-width rows is passed over:
    from a whole-width control the next whole-width one wins over either
    half of a pair just below it. A pair at the column's foot (or between
    rows that are not controls, as in the room) is only ever the next
    thing that way. In a browser, where Host and Find are off, Name,
    Address and Join are one column: Join is reached from the address by
    Down, as Enter in the address already joins. (Address and Join side
    by side, the first try, left Join unreachable there: a focused text
    field keeps Left and Right for its caret.)
  - **Rows say the longest the engine writes.** A server's row is two
    lines — the name ("<name>'s game", the name field holding 16
    characters) above the screen's words ("16/16 · playing · another
    version") — and a player's the same in a 58-point row ("you · host ·
    not ready"): side by side at 18 points, a server's longest words
    ran past their column over the name, as they do in the engine's
    prefab. Four player rows, the courtyard's most, show whole.
  - **Text sits in the middle.** Labels are centred: a UI text hangs from
    its box's top, so a label's box is one line tall about the control's
    middle. A text field draws its text from its own box's top-left, so
    each field sits inset in a slot (12 points in, one line tall about
    the middle) with its background a child, `Name box` /
    `Address box`, filling the slot under it: a press on a child picks
    as the control above it (`control_owning`), so the whole slot is the
    field's to a finger, and the field's text is drawn over its box
    (`sort_order` 101 to the box's 100). Texts are 18 to 28 points, 13
    to 20 CSS pixels on the phone.
  - **The text fields cannot be typed in on a phone's browser.** winit
    0.30's web backend does nothing on `set_ime_allowed` (its
    `platform_impl/web/window.rs`), and a canvas raises no soft keyboard,
    so a finger focuses the name or the address and no keyboard comes.
    Typing there is engine work bigger than this item: a hidden `<input>`
    (or `contenteditable`) the web player focuses while a field has the
    focus, inside the tap's own handler (iOS shows a keyboard only for a
    focus inside a user gesture), its `input` and composition events fed
    to `Input::typing`, its caret and value kept in step with the
    field's, and the page kept from scrolling to it — what eframe's web
    backend does with its hidden text agent. Until then a phone joins by
    `?join=ws://HOST:7778`, which opens the screen on the room, and
    presses Ready there; on the hosted pages there is no server to join.
  - **Not by game code.** The tick is not handed the frame's points
    (d159's Not yet), so a layout switched by orientation would be the
    game's pixel arithmetic on `Input::screen`; the square needs none.
    Below the floor — a shorter side under 270 CSS pixels, such as a 16:9
    box letterboxed in a portrait phone — the points stop shrinking and
    the square overflows; the courtyard's web page fills the screen.
  - The engine's own `assets/prefabs/lobby.prefab.ron` (what
    `cargo xtask new-game` copies) and the arena's copy are unchanged:
    the courtyard is the sample played on a phone.
  - The panel is drawn over the HUD while it shows: on a phone held
    sideways it covers the middle of the keys' line along the foot (a
    1200 × 600 window, its last 2 points), never the minimap or the gem
    count. The lobby is a screen the player is in, not a HUD beside play.

  **What the engines do.** Unreal's default DPI rule scales the UI by
  the viewport's shortest side — ours (d155), so a menu authored for
  that side fits both orientations. Godot's containers and Unity's
  layout groups place the controls; neither picks a size for a finger,
  which Apple's HIG (44 × 44 pt) and Material (48 × 48 dp) do. Unity's
  `TouchScreenKeyboard` and Godot's `DisplayServer.virtual_keyboard_show`
  raise the platform's keyboard on a phone; on the web both export a
  hidden input element for it — the work above.

- **A touch starts the sound in a browser** (`fanalor-core`,
  `app/web.rs`; `fanalor-audio`, `Audio::is_running`). The web player
  asked for the sound once, on the first key, click or touch — for a
  touch, on its pointer down (winit's `Touch` `Started`). The HTML
  standard's activating events are a key down (not Escape), a mouse
  button down, and a touch's or a pen's pointer *up* (`touchend`), never
  a touch's down, and Safari keeps to it: the ask was refused, spent,
  and the lift that would have worked was ignored — a touch-only player
  heard nothing. Now every key down, both ends of a click and of a touch
  ask (`resume`) until the page's `AudioContext` reports `running`
  (`Output::is_running`, read through cpal's WebAudio stream; natively
  always running): a touch's down, refused, is followed by its lift,
  which works, and a context a phone suspends later (a call, the page
  hidden) is asked again by the next gesture. Headless Chromium lets a
  touch's down through, so it could not show the fault on its own; the
  web test holds `AudioContext.resume` to the standard's list (below),
  as d105's `play.mjs` holds the page to its gesture rule.

**What the engines do.** Unreal's virtual joysticks feed the character's
movement input, whose speed is the walk speed times the stick's
deflection — the push is the speed; its third-person template has no run.
Unity's Starter Assets put a sprint button on their mobile canvas beside
jump, held by the thumb that also looks. Mobile shooters (PUBG Mobile,
Fortnite) sprint from the stick itself, pushed far forward. For the
controls shown, Unreal's CommonUI tracks the current input method —
mouse and keyboard, gamepad or touch — from the last input and lets the
UI swap its prompts on the change, and Unity's `PlayerInput` switches its
control scheme to the last device used and says so
(`onControlsChanged`). Ours takes Unreal's analog speed, with the run
speed as its top so a phone can go as fast as Shift, and the last-input
prompt of both, minus the mouse's button for the reasons above.

Rejected:

- **A run button**: it needs the right thumb, which looks and tags —
  Unity's sprint button has the same fault; a toggle would need a binding
  kind the map does not have.
- **A run on a far forward push only**: strafing and backing could never
  run, and the speed would step up at the threshold rather than rise.
- **A walk-only stick**: under 2 m in a second, the spec's acceptance.
- **A second, hidden text with the touch line in the scene**: one more
  entity to keep in step, for a line the game writes anyway; the gem
  count is written the same way.
- **The line kept by the game in a field**: the text itself already says
  which line is shown, and a game library reloaded mid-play keeps it.
- **Counting only a touch's lift as a gesture**: a browser that also
  takes the down (Chromium) would start a beat later for nothing, and a
  pen's down (a `MouseInput` in winit) activates nothing either; asking
  on every gesture until the context runs needs no list of which does.

**Pinned by**:

- `games/courtyard/tests/touch.rs`, on 1200 × 600 at 60 Hz:
  - the map alone: **a +100 px drag on the right half reads a turn of
    10.0 ± 1e-4** and no tag; a finger on the button presses `tag` and
    reads 0.0 on all four looks as it slides 100 px; one beside it, low
    in the right half, looks (6.0 ± 1e-4 up for 60 px) and does not tag;
    each way of the stick, a slide of 0.25 radius neither walks nor
    runs, 0.26 does both, a full one walks 1.0 and runs; the button and
    the look half never run.
  - the game: **60 frames of a thumb slid a full radius right walk
    4.15 m** (more than 2 m) **within 2° of the camera's right** at
    5.00 m/s (the run speed, ± 0.05); half a push goes **1.654 m/s**
    (5/3 ± 0.05); 10 frames of a 10 px drag on the right half **turn the
    camera 23.1°** (more than 10°), to the right, and do not tag; **a
    finger on the button tags** — the reload 1.467 s of 1.5 a frame
    after — **and turns the camera 0.0000°** (under 0.01°); a drag beside
    it turns 7.16° (more than 1°) and does not tag; **the controls line
    is the keys' on the first frame, where the scene put it, the touch
    screen's after a tap — under the gem count, its foot at 216, above
    the stick's quarter (from 300) — kept 60 frames after the finger
    lifts, and the keys' again, back in place, after `W`**.
  - Checked by mutation: without the run on the stick the walk is
    1.87 m and the networked one 2.00 m, both failing; without the area
    button the finger on it looks and does not tag, failing.
- `games/courtyard/tests/netplay.rs`: **a client's thumb walks its player
  3.39 m on the server** (more than 2.7 m; a walk-only stick goes 2.00)
  **at up to 5.00 m/s, the run speed** (± 0.05) over the 60 ms, 5 %-loss
  link, the client agreeing within 0.05 m (0.0000) once it stops. Without
  the run on the stick it fails: at most 2 m/s.
- `games/courtyard/src/controls/tests.rs`: a finger asks for the touch
  line, a key for the keys', a pad button (the left trigger too) or a
  stick at 0.9 for the pad's, a stick at 0.4, a held or let-go button, a
  repeat, a click or the mouse's motion for nothing; a key and a pad in
  one frame, the keys'; a finger with both, the touch line; the pad's
  line kept 60 frames, the touch line's after a finger, the pad's again
  after a stick, the keys' after `W`; every control the pad line names
  bound to it in the shipped map, its place the keys', unwrapped; words, wrap and place follow and are
  kept between; the touch line's box is under the gem count, above 216,
  16 short of the minimap; a scene without the line is left alone.
- `games/courtyard/tests/lobby.rs` (*2026-12-14*), the lobby screen
  headless on 844 × 390 and 390 × 844 CSS pixels at three device pixels
  each, and 1200 × 600 at one: the phones laid out on 540 points across
  their shorter side, 0.722 CSS pixels a point; **every control of the
  menu and of the room 52.0 CSS pixels tall on either phone** (72 on the
  desktop), a field counted with its background child, at least 48
  either way, a server row too; the panel inside the screen, each
  control inside the panel, no two overlapping; each button's label
  inside it and its words, measured with the face, narrower than it; a
  server row's name and words, and a player row's, at the longest the
  engine writes, each inside its line and the lines apart; no text under
  12 CSS pixels; four player rows laid out whole inside the list; the
  scaling the app loads from the project, not the default. A finger near
  the address box's corner, 2 CSS pixels in and outside the field's own
  inset box, focuses it on either phone. The arrows: Down from Name
  reaches Address, Join, then Host or Find, Right or Left the other, Up
  Join and on to Name; with Host and Find off, as in a browser, Down
  stops at Join and Up comes back to Name. Checked by mutation: with
  the controls back at 34 points it fails at 24.6 CSS pixels; with
  Address and Join side by side, the arrows' test fails, Down from the
  address missing Join.
- `games/courtyard/tests/pad_line.rs` (*2026-12-14*), the whole game on
  1200 × 600: the keys' line on the first frame; a pad's South button
  shows the pad's, kept 30 frames after it lets go; `W` the keys'; the
  right stick at 0.8 the pad's again. Set in the line's own style the
  pad's words are **498.9 points across, the keys' 520.5**, so the pad's
  fits wherever the keys' does. Checked by mutation: a pad asking for
  the keys' line fails the unit tests above.
- `games/courtyard/tests/screenshot.rs`: the first frame still matches
  its lavapipe reference (0 pixels differ), the keys' line in it.
- `crates/fanalor-core/tests/shipped_input_maps.rs` pins only 0.5.0's
  kinds (a named zone's stick or button) against stage 86's rule, the
  filter 170b brought for the template's jump button and drag; it covers
  courtyard's tag button and drag too (0.5.0's filter fails on the
  drag: "0.5.0 had no drags").
- `crates/fanalor-player/web/test/courtyard-touch.mjs`, in CI's web job
  after `courtyard.mjs`, on its build: on WebGPU and WebGL2, a page with
  touch, Chromium's own touch events (`Input.dispatchTouchEvent`) — a
  thumb slid 60 px up on the stick walks the player into the first gem,
  2 m ahead (the game logs "gem taken"; 0.3 to 1.1 s of holding,
  locally, against 30 s allowed for SwiftShader) and tags nothing; **the
  sound runs after the thumb lifts, the engine having asked inside an
  activating event** — `AudioContext.resume` is granted only inside the
  HTML standard's list, and before the fix the only asks were at start
  and on the touch's pointer down, both refused, failing the test; a
  finger on the button tags exactly once (alone, the tag "misses",
  logged), none more 2 s after it lifts.

**Tried by hand on a phone**: not yet at this stage; what to try is the
list below, for the user (the spec: "a real phone has to be tried by
hand"). *2026-12-13:* tried on an Android phone in Brave after 0.5.2, on
the hosted page; an iPhone not yet.

1. Landscape: the first touch turns the help line to the touch one; a
   key on an attached keyboard turns it back.
2. The left thumb in the bottom-left quarter walks where the camera
   looks; a small push walks slowly, a full one runs; the stick follows
   the thumb wherever it went down in that quarter.
3. A finger dragged on the right half turns the camera at a comfortable
   rate (scale 1.0, 2.5 rad/s for a drag of the screen's height in a
   second) — too fast or slow is the map's `scale`.
4. The tag button (75–95 % across, 55–90 % down): a tap tags, a drag on
   it does not turn the camera; walking with one thumb and tagging or
   looking with the other at once.
5. Portrait, and turning the phone while a thumb is down (zones are
   percent; a finger keeps its owner through a turn, 170a); the touch
   line, under the gem count, wraps beside the minimap.
6. No page scroll, zoom, text selection or long-press menu (the canvas
   is `touch-action: none`); sound starts as the first touch lifts —
   on an iPhone too.
7. Networked: a `courtyard-server` on the LAN and the phone at
   `?join=ws://HOST:7778`, beside a desktop player; walk, tag each
   other.
8. *2026-12-14:* the lobby on the phone, from step 7's `?join=`: the
   room whole in landscape and portrait, and turned between; Ready and
   Start pressed by a thumb at once, the names readable; Leave, then the
   menu whole too (its fields take a tap but no keyboard comes — known).
9. *2026-12-14:* a pad (on a desktop, or paired to the phone): the
   first stick push or button turns the help line to the pad's in the
   bottom-left, a key turns it back, a touch to the touch line.

## Not yet

- **No drawing of the touch controls**: the stick, the look half and the
  button are where thumbs fall, named by the help line, not shown (the
  spec's non-goal, an engine on-screen control; the platformer draws its
  own outlines).
- **The lobby's text fields on a phone's browser**: a tap focuses them
  and no keyboard comes (above: a hidden input the web player would
  focus). A phone joins by `?join=`.
- *2026-12-14:* the pad line and the lobby laid out for a phone are in
  (above, pinned by `controls/tests.rs` and `tests/lobby.rs`).
- **Not tried on a real phone** (above). *2026-12-13:* tried on an
  Android phone in Brave after 0.5.2, on the hosted page; an iPhone not
  yet.
