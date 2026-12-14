### Changed
- **The courtyard's lobby screen is laid out for a phone** (decision
  171): its `prefabs/lobby.prefab.ron` is a 524-point square, which fits
  the 540 points `UiScaling` lays a screen's shorter side out on, held
  either way; every control a finger presses is 72 points tall — 52 CSS
  pixels on a 390-pixel-tall phone, past Material's 48 dp and Apple's
  44 pt — in one column the arrows and a pad walk (Host and Find side by
  side at its foot, Ready and Start in the room), labels and the fields'
  text centred, a row's name and the screen's words about it on two
  lines that fit the longest the engine writes, and no text under 13
  CSS pixels. On a 1200 × 600
  window the panel now fits (the old 620-point one ran past the top and
  the foot). A phone's browser still raises no keyboard for the name and
  address fields (winit 0.30's web backend has none): a phone joins with
  `?join=ws://HOST:7778` and readies up in the room.
- **The courtyard's controls line names a pad** (decision 171): "Left
  stick walk   Left trigger run   Right stick look   Right trigger tag",
  from a frame in which a pad button or a stick past half way went down,
  in the keys' place; a key brings back the keys' line, a finger the
  touch line. `courtyard::controls::Line` gains `Pad` and the line
  `controls::PAD` (the courtyard is a sample, `publish = false`).
