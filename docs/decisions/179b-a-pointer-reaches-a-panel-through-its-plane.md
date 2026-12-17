# A pointer reaches a panel through its plane (stage 179b)

Stage 179a drew a UI panel in the world: a keypad by a door, a shop
sign, a scoreboard. Its buttons wore their face at rest — `UiControls`
read one pointer, the screen's. This stage presses them: the mouse or a
finger aimed at a panel hovers, presses, clicks, drags and types into
its controls as it does the HUD's.

## Prior art

- **Unreal**: `UWidgetInteractionComponent` traces a ray (from a hand, a
  camera, or the cursor through the viewport) to a `UWidgetComponent`,
  turns the hit into the widget's local coordinates through the quad's
  UV, and feeds Slate a *virtual user* of its own — a pointer index, its
  hover and capture state, its keyboard focus. The trace's channel
  decides what blocks it. One component, one virtual pointer.
- **Unity**: a world-space `Canvas` with a `GraphicRaycaster` and an
  event camera. The `EventSystem` raycasts every canvas and the physics
  scene for each pointer id, sorts the hits, and the nearest takes the
  pointer; `blockingObjects` (2D, 3D, all) says whether colliders in
  front stop it. Selection (focus) is one for the whole `EventSystem`.
- **Godot**: the "GUI in 3D" demo — an `Area3D` with a box collider on
  the quad, its `input_event` handing the hit position to a script that
  converts it into the `SubViewport`'s pixels and `push_input`s a copied
  event. Each viewport keeps its own hover and focus; the demo keeps
  pushing motion to the viewport while the button is held, so a drag
  leaves the quad's edge.
- **Bevy**: `bevy_picking` hits the mesh; the hit's UV maps into the
  render target an `UiTargetCamera` draws, and pointer events are
  forwarded to the UI there.

## Chosen

Unity's routing — the HUD, then panels, then the world, for every
pointer, with the solid colliders able to stand in front — over Unreal's
per-root pointer state, with Godot's capture of a held drag. No collider
on a panel and no UV read back: the panel is a plane the engine already
knows.

- **A plane, not a collider** (`UiPanel3D::hit(placement, ray)`, a
  `PanelHit { distance, point, inside, front }`): the ray met with the
  plane the drawn matrix's x and y axes span (its normal `x × y`), ahead
  of the ray's origin; `point` in the panel's points (the UI's top-left
  at the quad's top-left seen from the front); `inside` within the quad;
  `front` the side the renderer draws — `Winding::of` the matrix, so a
  panel mirrored by a negative scale is pressed on the face it shows,
  and one flat along z (z-scale 0, drawn with no culling) on both. The
  matrix is never inverted: a z-scale of 0 or a panel scaled to a few
  millimetres is met where it is drawn. `UiPanel3D::shows(hit)`: inside,
  and on the front unless double-sided. A scaled, turned, moved panel is
  met exactly; one whose x or y scale is 0 has no area and is met
  nowhere. A collider per panel would be a second
  shape to keep with `size`, in the physics world, for a test a plane does
  in a dozen multiplies.
- **Who gets a pointer** (`app/pointer3d/panels.rs`, between 178's
  sample and the controls' update): each pointer the HUD and the touch
  zones left (178's sample) walks the *interactive* panels it shows,
  nearest first, no further than `Pointer3D`'s reach and not behind the
  first solid collider `query3d::ray_from_outside` meets with
  `Pointer3D`'s filter — every solid blocks, as in 178. The first whose
  layout stops the pointer there (below) takes it; one whose part there
  does not — its bare part, a caption — lets the ray on to the panel
  behind it, as it lets it on to the world. **A centimetre's grace**
  (`FLUSH`): a panel hung flush on a wall's face is met even when the
  wall's hit rounds a hair nearer. The first pointer to reach a panel is
  its pointer this frame (fingers before the mouse, 178's order); the
  hit's point is its position; a press, a release, a finger lifted or
  taken away are its `went_down` / `went_up` (taken away: on no point,
  so nothing clicks — 178's cancel); the mouse's wheel its scroll.
- **The HUD's rule for what a panel stops**: where the panel's layout
  says `UiControls::blocks_pointer_at` — a control, a drawn rect, an
  image, anywhere while its list is open — the pointer is the UI's and
  the world sees nothing of it (no `Pickable` event, no hover). A panel's
  bare part and its texts alone pass the pointer on, to the next panel
  or the world, as the HUD's do
  (Godot's `mouse_filter` defaults, decision 178). The spec said "a
  pointer on a panel gives no world event"; a panel that is all drawn —
  a backdrop, as the courtyard's has — is exactly that, and a transparent
  label floating in front of a door does not eat the door's click.
- **While a list is open or a field typed in, every press is the UI's**
  (178's `takes_every_press`, now `pub`): when the open list or the
  focused field is on a panel, every pointer's press, wherever it is,
  is marked the UI's — it closes the list or ends the typing and reaches
  no `Pickable`, as on the HUD. `UiControls::took_press` says a frame's
  press was the UI's (it landed on a control, closed a list or ended
  typing); the courtyard's mouse look reads it so such a click does not
  grab the cursor.
- **Capture**: a press that lands on a panel's control holds that pointer
  for the panel until it lets go (`PanelPointers::settle` reads
  `UiControls::held_on`). While held, the pointer meets the panel's plane
  wherever it is — off its edge, behind a wall, the plane's point outside
  the quad — so a slider dragged past the panel's end reads 1.0 and a
  release off the button clicks nothing, as on the HUD. Off every 3D
  camera, or with the pointer gone, it lets go on no point. A panel
  despawned, made a sign or left without a picture mid-press is let go
  of at once; and while the controls do not run (the editor paused) the
  pointers are reset, so nothing held carries over.
- **`UiControls` keeps a pointer per root** (`ui/controls/roots.rs`):
  hovered, pressed and tip for the screen and for each panel that has a
  pointer or state; `update_with_panels(world, screen, panels, fonts,
  input)` takes each panel's layout and pointer
  (`PanelInput::new(panel, layout, pointer)`), and `update` is it with
  none. Each root hovers, presses, drags and clicks by its own pointer,
  so two fingers on two panels press both. What is one for the whole UI
  stays one, as Unity's selection and the keyboard are: the **focus**
  (a press on a HUD control or on a panel's text field takes it; a press
  on a panel's other controls leaves none, so a panel's button clicked
  once is not then pressed by Enter from across the room; a press on no
  control anywhere ends typing), the frame's `clicked`/`changed`/`submitted`,
  and the **open list** — one at a time, driven by its own root's
  pointer, closed unchanged by a press on any other root, and closed
  (`UiDropdown::open` false) when its panel drops out. Keyboard and
  pad navigation run in the focused control's root's layout. The wheel
  scrolls the HUD first; a panel only when the HUD scrolled nothing.
  Typing goes to the focused field wherever it is, the cursor anywhere.
  A root with no pointer this frame lets go of what it hovered and held.
- **Which panels' controls run** (`panel_layouts`): every panel a
  pointer is on, every panel the controls keep state for, and the ones
  the focus and an open list are on — alive, interactive, with a
  picture. A panel far off with no pointer costs nothing.
- **`UiPanel3D::interactive`** (true; `#[serde(default)]`, not written
  at its default): false makes a sign — no ray stops on it, its controls
  get no pointer and drop the focus. The inspector's *pointer* row.
- **Fingers and the editor as 178's**: a zone's finger is never a
  sample, so it never reaches a panel; in the editor the game view's
  pointers reach panels while playing, and nothing does while paused or
  in the scene view (`ui_controls_run`). A pointer's panel is let go of
  when the simulation resets.
- **The courtyard**: a 0.6 × 0.4 m panel on the north wall beside the
  doorway, Open and Close. A click is the server's: a client sends a
  `DoorCommand` (`postcard`, on the default layout's reliable ordered
  channel, which no part of the engine claims); where the match is
  decided (a server, or a run alone) it moves the hinge spring's rest to
  90° or 0° and puts a motor on the hinge while it turns —
  `speed = clamp(4 × (target − angle), ±2.5 rad/s)`, 60 N·m — until the
  door is within 2°, then takes it off again (giving back a motor the
  hinge had of its own; the courtyard's has none: a hinge limit of
  ±100° and a 0.15 Hz spring). The spring holds the door at its new
  rest, a player still pushes it, and a door shoved swings back to its
  rest, as before 179b it swung shut. A command that does not decode is
  warned once per peer; each command is logged at `debug`. The door's hinge gap went from 3 cm to 6 cm:
  the hinge runs up the middle of its 10 cm edge, and at 3 cm its back
  corner met the jamb near 40° — driven, the door stopped at 47°. A
  press a UI control took no longer grabs the cursor for mouse look.
- **For 173b's list**: `PanelInput` and `PanelHit` are records handed
  in and out, `#[non_exhaustive]` with a constructor (`PanelInput::new`)
  or read field by field. `UiPanel3D` is a component and stays
  exhaustive; its new field breaks a struct literal (changelog).

Rejected: a collider per panel (Godot's demo; a second shape to keep in
step); reading the hit back through the drawn quad's UVs (Bevy's; a GPU
read, and nothing headless); a separate `UiControls` per panel (Godot's
viewport per panel: two focused fields at once, and a press on one panel
would not end typing on another); taking the whole panel's area from the
world (a transparent sign in front of a door would eat its clicks).

## Measured

- `ui_panel3d_input` (core, headless, 800 × 600, a 1 × 0.5 m panel 2 m
  ahead, a 100 × 40-point button in its middle):
  - the cursor over the button's projected middle (within **0.5** px of
    the screen's) hovers it **in 1 frame**; press and release give
    **1** click and **0** world events; it takes the focus;
  - **2** points inside each of its four edges lands (**1** click each),
    **2** outside misses (not hovered, **0** clicks) — square on and
    with the panel turned **60°** about y;
  - a crate between: **0** clicks; the crate gone and the panel flush
    on a wall's face (1 cm off it): **1**;
  - a HUD button over it: the HUD's **1** click, the panel's **0**;
  - a slider pressed near its start (< **0.1**) and dragged off the
    panel's right edge reads **1.0 ± 0.01**;
  - a text field clicked, `abc` committed, reads **`abc`**; a click off
    every panel ends typing (`editing` is `None`);
  - the cursor swept between two panels' buttons: **1** exit and **1**
    enter, the right one hovered at the end;
  - a tap clicks **1** time; a finger in a touch zone on a button under
    it **0**, the mouse there **1**;
  - a `Pickable` behind a button: the button's click, **0** world
    events; through the panel's bare corner, the `Pickable`'s; the panel
    made a sign, **0** clicks on its button and the `Pickable`'s events;
  - a panel's list open, a click on a `Pickable` beside the panel:
    **0** world events (but enter/exit), `took_press`, the list closed
    and `dropdown.open` false; the next click is the `Pickable`'s; the
    panel made a sign with its list open closes it;
  - a press on a panel's button, the panel despawned or made a sign
    before the release: **0** clicks; the next click on the `Pickable`
    behind gives its press, release and click;
  - two fingers, each on one of two panels' buttons, held at once:
    **1** click each in the same frames;
  - a panel with only a caption in front of another: the ray passes its
    bare part, the button behind clicks **1** time;
  - a button clicked: no focus left (`focused` is `None`).
- `controls::tests::panels` (scene, 6): a panel's button hovered and
  clicked by its own pointer; the screen and a panel each hovering by
  theirs, a panel given no pointer letting go; a held slider dragged past
  its end reads **1.0 ± 0.01** and `held_on` is `None` after; a panel's
  field takes `abc` and a press on the screen ends typing; a panel's open
  list stays open (`dropdown.open`) until a press on the screen closes
  it; a panel no longer given drops the focus.
- `panel3d::tests::hit` (scene, 4): square on, the middle is (200, 100)
  at **2 m**; turned 60°, scaled and moved, a corner maps to **(4, 4)**;
  behind, off the edge, along the plane, pointing away and zero-scaled
  are met nowhere or outside; z-scale 0, the middle at (300, 100), **2 m**,
  front from both sides; scaled 0.004, met; mirrored along z, front from
  behind only.
- `door_panel` (courtyard): a client's click on Open — over a link that
  waits 60 ms ± 10 and loses 1 in 20 — turns the door past **80°** on
  the dedicated server in **55** frames (0.92 s), Close back under
  **10°** in **55**; alone, **47** and **48** frames. Sent open and
  settled, then shoved back for 0.3 s (to about 50°), the door is past
  **80°** again 8 s later; with a still motor left on (the review's
  brake) it stays at **41°** and the test fails. The hinge with no motor
  of its own has none once the door is there; one with a motor of its
  own gets it back.
- A mutation: the every-press marking taken out, the click off a
  panel's open list reaches the `Pickable` (the list test fails).
- A mutation each way: `FLUSH` taken out of the solid test, the crate
  in front gave a click (the crate test fails); `FLUSH` at −1 cm, the
  flush panel gave none (fails); the client's send removed, the door
  stays at **0°** on the server (`door_panel` fails).
- `ui/panels-20-pointed` / `ui/panels-20-no-pointer` (bench profile):
  a headless frame of 20 panels of 24 rects, the mouse moving between
  two panels' buttons every frame (each frame checked to move the
  hover), **0.23 ms**; the same frame with no mouse, **0.058 ms**. The
  pointer costs **0.17 ms** for 20 panels, most of it the pointed panel
  laid out twice, each layout visiting every `UiRect` of the world
  (179a's Not yet).

## Not yet

- **Pad navigation into a panel**: the pad moves the focus within the
  focused control's root, and a focus starts on the screen — nothing
  steps from the HUD onto a panel (spec: Not yet).
- The IME's candidate window is placed for a HUD field only; a panel's
  field typed in with an IME shows it where the last HUD field was.
- A pointed panel is laid out twice a frame, once to ask whether it
  stops the pointer, once for its controls.
- Pointers from anywhere but a screen camera: a hand or a laser in VR
  (Unreal's `WidgetInteractionComponent` on a controller).
- Per-player focus: two players on one screen share one focused field,
  as they share the keyboard.
- Pointer input into a render texture's 2D scene on a 3D surface.
- A panel in a merged side world (stage 181) is neither drawn nor
  pressed.
- The wheel scrolls a panel only for the mouse; a finger's drag does
  not scroll a panel's scroll area.
