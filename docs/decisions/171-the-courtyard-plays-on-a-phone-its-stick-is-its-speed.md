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
  the pads' own reads). A frame that asks for nothing touches nothing,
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
  - **A pad brings back the keys' line**: there is no pad line, and the
    keys' is what a pad player saw before.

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
  line, a key, a pad button or a stick past half way for the keys', a
  repeat, a click or the mouse's motion for nothing; a finger and a key
  in one frame, the touch line; words, wrap and place follow and are
  kept between; the touch line's box is under the gem count, above 216,
  16 short of the minimap; a scene without the line is left alone.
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

## Not yet

- **No drawing of the touch controls**: the stick, the look half and the
  button are where thumbs fall, named by the help line, not shown (the
  spec's non-goal, an engine on-screen control; the platformer draws its
  own outlines).
- **No pad line** in the help: a pad player reads the keys'.
- **The lobby screen** (`-- --lobby`, `?lobby`) is pressed by a finger as
  a pointer, not laid out for a phone.
- **Not tried on a real phone** (above). *2026-12-13:* tried on an
  Android phone in Brave after 0.5.2, on the hosted page; an iPhone not
  yet.
