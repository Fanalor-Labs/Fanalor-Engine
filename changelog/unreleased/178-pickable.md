### Added
- **Clicks on 3D surfaces** (stage 178): `Pickable`, a shared mark on a
  `Collider3D` or a 3D body (registered, a template, a checkbox in the
  inspector's 3D collision group, offered alone on a character). Each
  frame the mouse on the game's screen — its middle while the cursor is
  locked — and every finger no touch zone and no HUD control has are
  sampled before the HUD's controls update and cast
  `query3d::ray_from_outside` through the topmost 3D screen camera under
  them, last before the tick; `Tick::pointer_events_3d` hands the
  per-frame tick each
  `PointerEvent3D { pointer, kind, entity, body, point, normal, distance }`
  — `PointerId::Mouse` or `Finger(id)`, `PointerEventKind::Enter`, `Exit`,
  `Press(button)`, `Release(button)`, `Click(button)` for every mouse
  button — on a pickable the ray met, the collider or its body. Every
  solid collider blocks the ray. The HUD comes first: a control, a drawn
  panel or image, an open list or a typed-in field takes the pointer (and
  a press it took keeps its release); text alone does not. A cancelled
  finger or a button the lost focus let go of releases and exits with no
  click. `Tick::pointer_3d` (`Pointer3D`) says what each pointer is over
  (`hovered`, `hovered_by`, `is_hovered`) and sets the rays' filter and
  reach (every layer, solids, 1000 m by default). None while paused, the
  hover kept through it; forgotten on an editor's Stop. A `Pickable` with
  no 3D collider after 30 frames warns once. `Headless` has
  `pointer_events_3d` and `pointer_3d`. `PointerEvent3D`,
  `PointerEventKind` and `PointerId` are `#[non_exhaustive]`: a `match`
  keeps a `_` arm.
- **`query3d::ray_from_outside`**: a 3D ray that passes out of a solid
  shape it starts inside (Godot's `hit_from_inside = false`).
- **`UiControls::blocks_pointer_at`**: whether the HUD stops a pointer
  from reaching the world there — a control's press, or a drawn panel or
  image.
- **The courtyard's TV** is switched on and off by a click or a tap.
- **Benchmarks** `pick3d/1000-colliders` and
  `pick3d/1000-colliders-no-pointer`: the pick is their difference.
