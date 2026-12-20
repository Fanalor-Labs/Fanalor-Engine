### Fixed
- **The courtyard's camera turns by the mouse only while a click holds
  the cursor.** Its look actions bound the mouse's raw motion, which the
  engine reads whether or not the cursor is held (decision 159), so a
  free mouse swung the camera and the TV and the door's panel could not
  be aimed at, natively or in a browser. It now reads `mouse_look_*`
  only while the cursor is held, as the 3D template does; the pad and a
  finger on the right half look as before (stage 186's pass, decision
  186).
- **The editor opens a game on an empty scene, not the engine's demo.**
  Started with `--game` and no scene — as Fanalor Hub starts every
  project — it showed its three 2D checker sprites wherever the asset
  root had `sprites/checker.png`, which every game `new-game` makes
  copies; a game now opens on an empty scene in its own view.
- **A standalone game's upgrade step names no release that can go
  stale.** The `Cargo.toml`, README and `CLAUDE.md` that `new-game
  --standalone` (and Fanalor Hub's New project) write gave `v0.7.0` as
  the release to move to, whatever tag the game was pinned to; the step
  now reads `tag = "vX.Y.Z"` (and `git checkout vX.Y.Z` for an engine
  checkout), true on any tag and after any upgrade.
