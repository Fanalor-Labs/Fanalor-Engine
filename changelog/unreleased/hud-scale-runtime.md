### Added
- **A HUD size a game sets while it runs** (decision d159):
  `tick.ui.set_scale(scale)` makes every UI point `scale` times as big,
  on top of what `UiScaling` makes of the screen, from the next frame on
  — layout, drawing, text and the pointer's hit test alike — and
  `tick.ui.scale()` reads it. `UiControls::check_scale` refuses a scale
  outside 0.25 to 4; `set_scale` says why and keeps the last one. The
  editor's Stop puts it back to 1.
- **A HUD size row on the engine's options screen**: a slider on the
  Display tab of `assets/prefabs/options.prefab.ron`, 50% to 150%,
  applied as it moves and kept on Back in `ui.settings.ron`
  (`options::UiSettings`, `UI_OPTIONS_FILE`); `Settings::apply_saved`
  puts it back when the game starts. The platformer's pause menu has it
  through the engine's screen. A game's own copy of the prefab without a
  `HUD size` part has no row.
