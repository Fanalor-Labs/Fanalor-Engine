### Fixed
- **Hot reload works on Windows while the editor runs.** A rebuild of the
  game built the editor's executable too, which Windows will not replace
  while it is open, so after a change that touched the editor (a pull, a
  `git switch`) every reload failed until the editor was closed. The
  rebuild now builds the game's and the editor's libraries only, still
  together so the game gets the editor's features (#244).
- **A reload that did not take is said over the scene.** A game that did
  not build, or that the editor refused, was named only in the Game menu
  and the log, and a refused library not even in the menu; a line along
  the top of the viewport now says so, with the whole reason on hover.
  When the engine's or the editor's own code changed since the editor
  started, it says to close the editor and open it again (#244).
- **Play after a hot reload no longer crashes the editor.** Each load of
  a game's library counted the component registry's stamps from zero
  again, so the reloaded game's registry looked unchanged and the prefab
  store kept a copy whose functions were in the unloaded library: a
  prefab it read after that crashed the editor. A registry now
  takes its stamps from the editor's own counter, and the store's copy is
  renewed before the old library is closed (#246).
