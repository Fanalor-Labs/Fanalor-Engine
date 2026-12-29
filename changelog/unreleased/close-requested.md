### Added
- **A game is told that its window is closing: `tick.close_requested()`.**
  Closed by its cross, by Alt+F4 or from the task bar, a game gets one
  last frame with it true, where it can save, and then ends as it does
  after `tick.quit()`: what it had not written yet used to be lost. No
  answer is needed for the window to close, and a minimised window, a
  scene still loading and a paused game are told too. In a browser it
  comes as the page is left, when the browser says so, which on a phone it
  may not; the editor closing does not tell the game in Play (a game's
  request, decision d170).
- `Headless::request_close`: a test asks for that close, and the next frame
  stepped is the game's last.
