### Added
- **`fanalor-core`: a UI panel pressed through the pointer's ray**
  (stage 179b): every pointer the HUD and the touch zones leave meets the
  nearest interactive `UiPanel3D` on its ray — inside its quad, on its
  front unless double-sided, nearer than the first solid collider (1 cm's
  grace for a panel flush on a wall) — and the point it meets, in the
  panel's points, is that panel's pointer: its buttons hover and click,
  sliders drag, lists open, scroll areas take the wheel, text fields take
  the focus and the keyboard. Where a panel's control or drawn rect is
  under it, the world gets no pointer event; a press on a panel's control
  keeps the pointer for the panel until it is let go. Fingers as 178's
  (a zone's finger never); the editor's game view while playing.
- **`fanalor-scene`: `UiControls` keeps a pointer per UI root**:
  `update_with_panels(world, screen, panels, fonts, input)` takes each
  panel's layout and pointer (`PanelInput::new(panel, layout, pointer)`,
  `#[non_exhaustive]`); `held_on(root)` and `roots()` read each root's
  state. The focus, the open list and the frame's clicks stay one.
  `UiPanel3D::hit(placement, ray)` → `PanelHit { distance, point,
  inside, front }` (`#[non_exhaustive]`) and `UiPanel3D::shows(hit)` meet
  a ray with a panel's plane. `UiPanel3D::interactive` (default true, not
  written at its default) and `with_interactive`.
- **`fanalor-editor`**: the UI panel inspector's *interactive* checkbox.
- **Courtyard**: a panel beside the doorway whose Open and Close buttons
  swing the door — a client's click is sent to the server as a
  `DoorCommand`, which drives the hinge's new motor to 90° or 0°
  (`courtyard::door`).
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
  47°.
  A press a UI control took no longer grabs the cursor for mouse look.
