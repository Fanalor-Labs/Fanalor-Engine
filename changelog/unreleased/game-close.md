### Added
- **A game can quit from its tick: `tick.quit()`.** A Quit or "Leave the
  game" button needs no window frame to click, which full screen has
  none of (#257). The frame finishes, then the game ends the way closing
  its window does — the window closes, a network session tells the
  server it left, the sound stops. In the editor it stops Play; in a
  browser the game stops and the page stays with its last frame; a
  dedicated server (`fanalor-server`) stops its run and tells its clients
  it shut down. `Headless::quit_requested` says a headless game asked,
  and `UiFrame::take_game_quit` hands the request to an editor UI
  (decision d162).
