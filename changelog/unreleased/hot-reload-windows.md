### Fixed
- **Hot reload works on Windows while the editor runs.** A rebuild of the
  game built the editor's executable too, which Windows will not replace
  while it is open, so after a change that relinked the editor (a pull, a
  `git switch`) every reload failed until the editor was closed. The
  rebuild now builds the game's and the editor's libraries only, still
  together so the game gets the editor's features (#244).
- **A reload that did not take is said over the scene.** A game that did
  not build, or that the editor refused, was named only in the Game menu
  and the log, and a refused library not even in the menu; a line along
  the top left of the viewport now says so, with the whole reason on
  hover, until a build or a load of the game takes. When the rebuilt game
  no longer matches the editor that built it — the engine types they
  share moved, or another engine version or toolchain was picked up — it
  says to close the editor and open it again (#244).
- **Play after a hot reload no longer crashes the editor.** Each load of
  a game's library counted the component registry's stamps from zero
  again, so the reloaded game's registry looked unchanged and the prefab
  store kept a copy whose functions were in the unloaded library: a
  prefab it read after that crashed the editor. A registry now takes its
  stamps from the counter of the code that made it, and the store's copy
  is renewed at the swap (#246).
- **Nothing in the editor can reach an unloaded game.** A prefab edited
  in context, a network play client, a scene read in flight and a
  replication server could still hold the old library's code when a
  reload unloaded it, and crash on their next use. The editor now never
  unloads a game library while it runs: one replaced or unloaded stays
  loaded until the editor exits, at the cost of a copy of it in the
  temporary folder per load, removed by the next editor. Network play
  clients run the rebuilt game too, as the host does (#246).
- **An app drops its game last**, so a game library closed by a host of
  its own (`GameLibrary::close`) is not unloaded under the world's
  storages when the app goes (#246).
