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
  loaded until the editor exits. A network play session running when a
  rebuilt game comes is ended first, the old game taking away the
  players of the peers leaving, then the game is swapped in and the
  session started again with as many clients, joining anew; the Network
  window says so. While Play is paused the rebuilt game waits for it to
  resume, as a paused game would not hear its peers leave (#246).
- **What a reload keeps on disk is said.** Each load of a game is made
  from a copy of its library, kept while it is loaded. The copies now go
  in a `fanalor-games` folder beside the library, in the build's target
  folder, rather than the temporary folder, which may be held in memory
  (they go there still when the folder beside it cannot be written, on
  Unix in a folder only this user may write to). The
  Game menu says how much the libraries the editor is done with hold,
  and past 2 GB so does a line over the scene; they are removed by the
  next load of a game into that folder once the editor has exited, or by
  `cargo clean`. On Linux a debug game's copy holds its debug
  information (about 180 MB for the platformer); on Windows and macOS it
  is a few megabytes. Loading a game no longer removes the copies of
  another editor or test still running (#246).
- **An app drops its game last**, so a game library closed by a host of
  its own (`GameLibrary::close`) is not unloaded under the world's
  storages when the app goes (#246).
