### Added
- **`fanalor-core`: a UI panel pressed through the pointer's ray**
  (stage 179b): every pointer the HUD and the touch zones leave meets the
  nearest interactive `UiPanel3D` on its ray — inside its quad, on its
  front unless double-sided, nearer than the first solid collider (1 cm's
  grace for a panel flush on a wall) — and the point it meets, in the
  panel's points, is that panel's pointer: its buttons hover and click,
  sliders drag, lists open, scroll areas take the wheel, text fields take
  the focus and the keyboard. Where a panel's control or drawn rect is
  under it, the world gets no pointer event, and a panel's bare part lets
  the ray on to the panel behind; while a list is open or a field typed
  in, every press is the UI's and reaches no `Pickable`. A press on a
  panel's control keeps the pointer for the panel until it is let go,
  or until the panel is despawned or made a sign. A panel's text field
  takes the focus; its other controls leave none. Fingers as 178's
  (a zone's finger never); the editor's game view while playing.
- **`fanalor-scene`: `UiControls` keeps a pointer per UI root**:
  `update_with_panels(world, screen, panels, fonts, input)` takes each
  panel's layout and pointer (`PanelInput::new(panel, layout, pointer)`,
  `#[non_exhaustive]`); `held_on(root)` and `roots()` read each root's
  state. The focus, the open list and the frame's clicks stay one; an
  open list whose panel drops out is closed (`UiDropdown::open` false).
  `took_press()`: the frame's press was the UI's (on a control, or one
  that closed a list or ended typing). `takes_every_press` is public.
  `UiPanel3D::hit(placement, ray)` → `PanelHit { distance, point,
  inside, front }` (`#[non_exhaustive]`) and `UiPanel3D::shows(hit)` meet
  a ray with a panel's plane — the plane of its drawn x and y axes, its
  front the face the renderer draws, so a panel flat along z or scaled
  small is met where it is drawn. `UiPanel3D::interactive` (default true, not
  written at its default) and `with_interactive`.
- **`fanalor-editor`**: the UI panel inspector's *interactive* checkbox.
- **Courtyard**: a panel beside the doorway whose Open and Close buttons
  swing the door — a client's click is sent to the server as a
  `DoorCommand`, which moves the hinge spring's rest to 90° or 0° and
  puts a motor on the hinge until the door is there, then takes it off
  (`courtyard::door`). The hinge carries no motor of its own — its limit
  of ±100° and its 0.15 Hz spring as before — so a door shoved swings
  back to its rest. A command that does not decode is warned once per
  peer.
- **Bench `ui/panels-20-pointed`** and **`ui/panels-20-no-pointer`**: a
  headless frame of 20 panels with the mouse moving between two panels'
  buttons, and without it.

### Changed
- **Breaking, `fanalor-scene`: `UiPanel3D` has an `interactive` field**
  (a component, so exhaustive). Code writing a `UiPanel3D` field by field
  adds `interactive: true` or ends with `..UiPanel3D::default()`; or
  builds it with `UiPanel3D::new(size)` and the `with_*` setters.
- **`fanalor-scene`: `UiControls::update` is `update_with_panels` with
  no panels**: a world with no panel behaves as before. A `UiTextField`'s
  scroll is computed for a field on a panel too.
- **Courtyard**: the door's hinge gap is 6 cm, up from 3 cm: at 3 cm its
  back corner met the jamb near 40°, and the panel's motor stopped it at
  47°. A press the UI took (`UiControls::took_press`) no longer grabs the
  cursor for mouse look.
