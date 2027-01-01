### Fixed

- `fanalor-core`: an on-screen button that is an action — an `Area` bound
  to `Hold` — hears a tap while a text field is typed in, which ends the
  typing too: a chat or a window with a field closes with one tap. Sticks,
  drags, and a `Hold` on a half or a quarter of the screen stay still
  while typing (#292).

### Added

- `fanalor-scene`: `UiControls::only_typing_takes_press_at`, whether a
  press would be the controls' only because a field is typed in.
