### Added
- **A game can ask how big the screen is in UI points:
  `tick.ui.screen()`.** The size the HUD is laid out on this frame, in the
  unit of a `UiRect` and of `tick.measure_text`: the window's pixels after
  the display's scale, the shrink on a small screen and the player's HUD
  size. In the editor it is the game view's; with no screen, on a
  dedicated server, it is zero (a game's request, decision d168).
- `tick.ui.pixels_per_point()`: how many physical pixels a point is, to
  turn a cursor's or a finger's position into points.
