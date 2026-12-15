### Added
- **Clicks on 3D surfaces** (stage 178): `Pickable`, a shared mark on a
  `Collider3D` or a 3D body (registered, a template, a checkbox in the
  inspector's 3D collision group). Each frame before the tick the mouse
  on the game's screen and every finger no touch zone and no HUD control
  has cast `query3d::ray` through the topmost 3D screen camera under it;
  `Tick::pointer_events_3d` hands the per-frame tick each
  `PointerEvent3D { pointer, kind, entity, body, point, normal, distance }`
  — `PointerId::Mouse` or `Finger(id)`, `PointerEventKind::Enter`, `Exit`,
  `Press(button)`, `Release(button)`, `Click(button)` — on a pickable the
  ray met, the collider or its body. Every solid collider blocks the ray.
  `Tick::pointer_3d` (`Pointer3D`) says what each pointer is over
  (`hovered`, `hovered_by`, `is_hovered`) and sets the rays' filter and
  reach (every layer, solids, 1000 m by default). None while paused or
  editing; a `Pickable` on a 2D entity warns once. `Headless` has
  `pointer_events_3d` and `pointer_3d`. `PointerEvent3D` and
  `PointerEventKind` are `#[non_exhaustive]`: a `match` on the kind keeps
  a `_` arm.
- **The courtyard's TV** is switched on and off by a click or a tap.
- **Benchmark** `pick3d/1000-colliders`.

